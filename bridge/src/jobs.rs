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
    fn nothing_runs_without_the_thread() {
        let q = Queue::new();
        assert_eq!(q.ask(Duration::from_millis(20), || 1), None);
    }
}
