//! Process groups: kills of a whole group.

/// `SIGKILL` to the group `pgid`; `ESRCH` and `EPERM` are ignored.
pub fn kill_group(pgid: i32) {
    // pgid 0 and 1 would name the caller's own group or every process.
    if pgid > 1 {
        // SAFETY: killpg has no memory effects.
        unsafe { libc::killpg(pgid, libc::SIGKILL) };
    }
}

/// `SIGKILL` to the process `pid` only; errors are ignored.
pub fn kill_process(pid: i32) {
    if pid > 1 {
        // SAFETY: kill has no memory effects.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}

/// This process leads its own process group (`getpgrp() == getpid()`).
pub fn is_group_leader() -> bool {
    // SAFETY: both calls only return ids.
    unsafe { libc::getpgrp() == libc::getpid() }
}
