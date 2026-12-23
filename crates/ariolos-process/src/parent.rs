//! The parent watch of an `ariolos score` worker. Workers lead their own sessions and read stdin
//! to EOF, so after a SIGKILL of their parent nothing ends one that is still working: its
//! timeout and memory cap are the parent's. The parent marks the workers it spawns with
//! [`MARKER`]; a marked worker records its parent at start, and a thread ends it once
//! `getppid()` names another process: its whole process group when it leads one, else only
//! itself. A worker behind a wrapper that spawns it as its own child keeps the wrapper as its
//! parent, which outlives the process that set the marker: those are not covered.

use std::io;
use std::thread;
use std::time::Duration;

use crate::group::{is_group_leader, kill_group, kill_process};

/// The variable a parent sets to `1` on the workers it spawns.
pub const MARKER: &str = "ARIOLOS_PARENT_WATCH";
/// How often a marked worker reads its parent.
pub const INTERVAL: Duration = Duration::from_secs(1);

/// [`watch`] every [`INTERVAL`] when this process carries `ARIOLOS_PARENT_WATCH=1`; the CLI calls
/// it for its `score` commands only. A watch that cannot start leaves the worker unwatched.
pub fn watch_if_marked() {
    if std::env::var_os(MARKER).is_some_and(|value| value == "1") {
        let _ = watch(INTERVAL);
    }
}

/// Starts the watch of the parent this process has now.
pub fn watch(every: Duration) -> io::Result<()> {
    let parent = parent();
    thread::Builder::new()
        .name("parent-watch".into())
        .spawn(move || loop {
            thread::sleep(every);
            if self::parent() != parent {
                end();
            }
        })
        .map(drop)
}

fn parent() -> libc::pid_t {
    // SAFETY: getppid has no preconditions and cannot fail.
    unsafe { libc::getppid() }
}

/// SIGKILL to this process's group when it leads it (a worker's `setsid`), else to itself only,
/// so a marked process started inside someone else's group never signals that group.
fn end() -> ! {
    // SAFETY: getpid has no preconditions and cannot fail.
    let own = unsafe { libc::getpid() };
    if is_group_leader() {
        kill_group(own);
    }
    kill_process(own);
    // SAFETY: _exit ends the process without running anything else; SIGKILL came first.
    unsafe { libc::_exit(1) }
}
