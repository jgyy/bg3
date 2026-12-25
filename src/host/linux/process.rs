//! What `/proc` tells of a process.

/// How many bytes process `pid` has read from the disk so far (None for one that is gone).
pub fn bytes_read(pid: i32) -> Option<u64> {
    let told = std::fs::read_to_string(format!("/proc/{pid}/io")).ok()?;
    told.lines().find_map(|line| line.strip_prefix("read_bytes:")).and_then(|n| n.trim().parse().ok())
}
