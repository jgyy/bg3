//! The processes of a Mac, which has no `/proc`: the pids running (`proc_listallpids`), a process's executable
//! (`proc_pidpath`) and the arguments it was started with (`sysctl kern.procargs2`).

use std::ffi::{c_int, c_void};
use std::path::PathBuf;

/// The longest path `proc_pidpath` answers (`PROC_PIDPATHINFO_MAXSIZE`).
const PATH_MOST: usize = 4096;
/// `CTL_KERN`.
const CTL_KERN: c_int = 1;
/// `KERN_ARGMAX`: the most a process's arguments and environment take.
const KERN_ARGMAX: c_int = 8;
/// `KERN_PROCARGS2`: a process's argument count, executable, arguments and environment.
const KERN_PROCARGS2: c_int = 49;

extern "C" {
    /// Writes the pids of every process into `buffer`; answers how many bytes it wrote (or would).
    fn proc_listallpids(buffer: *mut c_void, size: c_int) -> c_int;
    /// Writes the path of `pid`'s executable into `buffer`; answers its length (0 when it has none to tell: a
    /// process gone, or one that has exited and waits to be reaped).
    fn proc_pidpath(pid: c_int, buffer: *mut c_void, size: u32) -> c_int;
    /// Writes what `pid` has used so far into `buffer`, in the form `flavor` names; 0 where it did.
    fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
}

/// `RUSAGE_INFO_V2`: the first form that tells of the disk.
const RUSAGE_INFO_V2: c_int = 2;
/// How many numbers of eight bytes that form is, and which of them says how many bytes were read from the disk (`ri_diskio_bytesread`).
const RUSAGE: (usize, usize) = (20, 18);

/// How many bytes process `pid` has read from the disk so far (None for one that is gone).
pub fn bytes_read(pid: i32) -> Option<u64> {
    let mut used = [0u64; RUSAGE.0];
    // SAFETY: a buffer of the size that form has.
    let told = unsafe { proc_pid_rusage(pid, RUSAGE_INFO_V2, used.as_mut_ptr() as *mut c_void) };
    (told == 0).then_some(used[RUSAGE.1])
}

/// The pids of every process, lowest first.
pub fn pids() -> Vec<i32> {
    // SAFETY: asked first for the count (no buffer), then with a buffer of more than that many pids.
    let mut all = unsafe {
        let count = proc_listallpids(std::ptr::null_mut(), 0).max(0) as usize + 64;
        let mut buffer = vec![0i32; count];
        let filled = proc_listallpids(buffer.as_mut_ptr() as *mut c_void, (count * std::mem::size_of::<i32>()) as c_int).max(0) as usize;
        buffer.truncate(filled.min(count));
        buffer
    };
    all.retain(|pid| *pid > 0);
    all.sort_unstable();
    all
}

/// The executable of process `pid` (None for one that is gone, or has exited and waits to be reaped).
pub fn executable(pid: i32) -> Option<PathBuf> {
    let mut buffer = vec![0u8; PATH_MOST];
    // SAFETY: a buffer of the size told.
    let length = unsafe { proc_pidpath(pid, buffer.as_mut_ptr() as *mut c_void, PATH_MOST as u32) };
    (length > 0).then(|| PathBuf::from(String::from_utf8_lossy(&buffer[..length as usize]).into_owned()))
}

/// The arguments process `pid` was started with, its own name first (empty for a process that is gone or another
/// user's).
pub fn arguments(pid: i32) -> Vec<String> {
    let mut most: c_int = 0;
    let mut size = std::mem::size_of::<c_int>();
    // SAFETY: each sysctl is handed a buffer and that buffer's size.
    let raw = unsafe {
        if libc::sysctl([CTL_KERN, KERN_ARGMAX].as_mut_ptr(), 2, &mut most as *mut c_int as *mut c_void, &mut size, std::ptr::null_mut(), 0) != 0 || most <= 0 {
            return Vec::new();
        }
        let mut buffer = vec![0u8; most as usize];
        let mut size = buffer.len();
        if libc::sysctl([CTL_KERN, KERN_PROCARGS2, pid].as_mut_ptr(), 3, buffer.as_mut_ptr() as *mut c_void, &mut size, std::ptr::null_mut(), 0) != 0 {
            return Vec::new();
        }
        buffer.truncate(size);
        buffer
    };
    parse_arguments(&raw)
}

/// The arguments in what `kern.procargs2` answers: the argument count, the executable's path, padding, then each
/// argument, every string ended by a NUL.
fn parse_arguments(raw: &[u8]) -> Vec<String> {
    let Some((count, rest)) = raw.split_first_chunk::<4>() else { return Vec::new() };
    let count = i32::from_ne_bytes(*count).max(0) as usize;
    // (Past the executable's path and the NULs that pad it.)
    let path_end = rest.iter().position(|b| *b == 0).unwrap_or(rest.len());
    let padding = rest[path_end..].iter().position(|b| *b != 0).unwrap_or(rest.len() - path_end);
    rest[path_end + padding..].split(|b| *b == 0).take(count).map(|a| String::from_utf8_lossy(a).into_owned()).collect()
}

/// Whether process `pid` is still there (one that may not be signalled is).
pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 sends nothing: it only asks whether the process can be signalled.
    pid > 0 && (unsafe { libc::kill(pid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_among_the_processes() {
        let me = std::process::id() as i32;
        assert!(pids().contains(&me));
        assert_eq!(executable(me).and_then(|p| p.canonicalize().ok()), std::env::current_exe().ok().and_then(|p| p.canonicalize().ok()));
        assert_eq!(arguments(me), std::env::args().collect::<Vec<_>>());
        assert!(alive(me) && !alive(i32::MAX - 7) && !alive(0));
        assert_eq!(executable(i32::MAX - 7), None);
    }

    #[test]
    fn arguments_are_read_past_the_executable_s_path() {
        let mut raw = 3i32.to_ne_bytes().to_vec();
        raw.extend(b"/Applications/Game.app/Contents/MacOS/Game\0\0\0\0Game\0-NoLauncher\x001\0HOME=/Users/x\0");
        assert_eq!(parse_arguments(&raw), ["Game", "-NoLauncher", "1"]);
        assert!(parse_arguments(&[1, 0]).is_empty());
    }
}
