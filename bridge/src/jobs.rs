//! Work handed from the server's threads to the game's own threads.
//!
//! The game must be touched from its own threads: Osiris from the thread that runs the story (it calls
//! `COsiris::Event`), input and the window from the main thread (it polls SDL every frame), the UI from the thread
//! that updates the Noesis views. A request becomes a job on one of the queues; that thread runs the queue the next
//! time it passes through the bridge, and the job sends its answer back to the waiting request.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

/// A piece of work for a game thread.
pub type Job = Box<dyn FnOnce() + Send + 'static>;

/// A queue of jobs for one thread, with a count of how often that thread came by to run it.
pub struct Queue {
    /// what the thread has yet to run, oldest first
    jobs: Mutex<VecDeque<Job>>,
    /// how many times the thread ran the queue (its "frames")
    runs: AtomicU64,
}

impl Queue {
    /// An empty queue.
    pub const fn new() -> Self {
        Queue { jobs: Mutex::new(VecDeque::new()), runs: AtomicU64::new(0) }
    }

    /// Adds a job.
    pub fn push(&self, job: Job) {
        if let Ok(mut q) = self.jobs.lock() {
            q.push_back(job);
        }
    }

    /// Runs every job waiting now (jobs they add wait for the next run); answers how many ran.
    pub fn run_all(&self) -> usize {
        self.runs.fetch_add(1, Ordering::Relaxed);
        let jobs: Vec<Job> = match self.jobs.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => return 0,
        };
        let n = jobs.len();
        for job in jobs {
            crate::guard("job", (), job);
        }
        n
    }

    /// Runs every job waiting now and, when some did run, stays for those that follow: each job that comes in within
    /// `linger_us` microseconds of the last one run is run as well, for `most_us` microseconds in all; answers how many
    /// ran. A thread that passes by once a frame answers one question a frame otherwise, and whoever asks, asks the next
    /// as soon as it has the answer: a bot's step of a few hundred questions took ten seconds and more that way, a frame
    /// each (67 ms a question at the game's own pace). Nothing is waited for where nothing was waiting.
    pub fn run_lingering(&self, linger_us: u64, most_us: u64) -> usize {
        let mut ran = self.run_all();
        let began = crate::speed::real_us();
        if ran == 0 || began == 0 {
            return ran;
        }
        let mut last = began;
        loop {
            let waiting = self.jobs.lock().map(|q| !q.is_empty()).unwrap_or(false);
            if waiting {
                ran += self.run_all();
                last = crate::speed::real_us();
            } else {
                std::hint::spin_loop();
            }
            let now = crate::speed::real_us();
            if now.saturating_sub(last) >= linger_us || now.saturating_sub(began) >= most_us {
                return ran;
            }
        }
    }

    /// How many times the thread has run the queue.
    pub fn runs(&self) -> u64 {
        self.runs.load(Ordering::Relaxed)
    }

    /// Runs `f` on the queue's thread and waits up to `timeout` for its answer.
    pub fn ask<T: Send + 'static>(&self, timeout: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        self.push(Box::new(move || {
            let _ = tx.send(f());
        }));
        rx.recv_timeout(timeout).ok()
    }
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

/// Jobs for the game's main thread (input, the window).
pub static MAIN: Queue = Queue::new();

/// Jobs for the thread that runs the story (Osiris).
pub static STORY: Queue = Queue::new();

/// Jobs for the thread that updates the UI (Noesis views).
pub static UI: Queue = Queue::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_answers_through_ask() {
        static Q: Queue = Queue::new();
        let runner = std::thread::spawn(|| {
            for _ in 0..200 {
                Q.run_all();
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        assert_eq!(Q.ask(Duration::from_secs(2), || 6 * 7), Some(42));
        runner.join().unwrap();
        assert!(Q.runs() > 0);
    }

    #[test]
    fn a_thread_that_answered_stays_for_the_next_question() {
        static Q: Queue = Queue::new();
        static RUNS: AtomicU64 = AtomicU64::new(0);
        // One pass of the thread, as soon as the first question waits: the second, asked on its answer, is answered in the same pass.
        let runner = std::thread::spawn(|| {
            while Q.jobs.lock().unwrap().is_empty() {
                std::thread::yield_now();
            }
            RUNS.store(Q.run_lingering(200_000, 2_000_000) as u64, Ordering::Relaxed);
        });
        assert_eq!(Q.ask(Duration::from_secs(2), || 1), Some(1));
        assert_eq!(Q.ask(Duration::from_secs(2), || 2), Some(2));
        runner.join().unwrap();
        assert_eq!(RUNS.load(Ordering::Relaxed), 2);
        // With nothing waiting, nothing is waited for.
        let idle = Queue::new();
        let began = std::time::Instant::now();
        assert_eq!(idle.run_lingering(5_000_000, 5_000_000), 0);
        assert!(began.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn nothing_runs_without_the_thread() {
        let q = Queue::new();
        assert_eq!(q.ask(Duration::from_millis(20), || 1), None);
    }
}
