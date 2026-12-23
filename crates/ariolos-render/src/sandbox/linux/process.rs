//! The wait for a forked child.

use super::confine::FAIL;

/// `waitpid` a child, returning `code` or `128+signal`; retries on `EINTR`.
pub(super) fn reap(child: libc::pid_t) -> i32 {
    loop {
        let mut status = 0;
        // SAFETY: a plain wait on an owned child.
        let got = unsafe { libc::waitpid(child, &mut status, 0) };
        if got < 0 {
            if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            return i32::from(FAIL);
        }
        if libc::WIFEXITED(status) {
            return libc::WEXITSTATUS(status);
        }
        if libc::WIFSIGNALED(status) {
            return 128 + libc::WTERMSIG(status);
        }
    }
}
