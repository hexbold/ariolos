//! The OOM preference of a worker.

use std::io;

fn last() -> io::Error {
    io::Error::last_os_error()
}

/// `oom_score_adj` 1000 on this process (inherited), so the OOM killer takes a runaway worker
/// before anything else on the host. Only Landlock makes it one-way: an unprivileged process
/// may lower it again, but the worker cannot write under `/proc`.
pub(super) fn prefer_oom_kill() -> io::Result<()> {
    let value = b"1000";
    // SAFETY: a static NUL-terminated path; no allocation (this runs after a test's fork).
    let fd = unsafe {
        libc::open(
            c"/proc/self/oom_score_adj".as_ptr(),
            libc::O_WRONLY | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(last());
    }
    // SAFETY: one write of a static buffer to the owned fd, then its close.
    let written = unsafe { libc::write(fd, value.as_ptr().cast(), value.len()) };
    let result = if written == value.len() as isize {
        Ok(())
    } else {
        Err(last())
    };
    // SAFETY: closing the owned fd.
    unsafe { libc::close(fd) };
    result
}
