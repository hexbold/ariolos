//! The layers a score worker applies to itself: [`prepare`] allocates (the Landlock ruleset
//! and its rules, the seccomp program), then
//! [`apply`] makes only syscalls, so [`probe`] can run it in a child forked from a
//! threaded process. In order: the tmp check, `oom_score_adj` 1000 (a runaway worker goes first),
//! a user+net+ipc+pid namespace set, tighten-only `RLIMIT_NPROC`/`AS`/`CPU`/`FSIZE`/`NICE`/
//! `RTPRIO`/`SIGPENDING`/`MEMLOCK`, a capability drop, PDEATHSIG, `no_new_privs`, Landlock (the
//! tmp read-write, the null and random devices, the binary and the spec's files read-only, no
//! execute anywhere) and the seccomp deny-list. Then one fork: the child is pid 1 of
//! the new pid namespace and runs the worker; the caller waits for it and leaves with its exit
//! code or fatal signal. As pid 1 the worker ignores its own SIGABRT, so an `abort()` (an
//! allocation past `RLIMIT_AS`) ends in glibc's fault instruction: the spawning process sees
//! SIGSEGV where an unconfined worker gives SIGABRT, and maps both to `runtime_failed`.
//! `RLIMIT_CPU`'s SIGXCPU is ignored the same way, so its hard limit (a second later) ends the
//! worker by SIGKILL. No nice or idle I/O class: the window waits for engravings. Each step
//! belongs to a layer ([`Missing`]); the probe's child exits with the failed one's code, so
//! the spawning process's preflight can name it.

use std::io;
use std::os::unix::io::RawFd;
use std::path::Path;

use ariolos_process::limits::{self, Resource};

use super::confine::{
    drop_caps, open_rule, set_no_new_privs, tighten, validate_job, FAIL, NPROC, SIGPENDING,
};
use super::priority::prefer_oom_kill;
use super::{landlock, process, seccomp};
use crate::sandbox::worker::{Missing, WorkerSpec};

/// `RLIMIT_FSIZE`: what one file in the tmp may reach (the replies go to pipes).
const FILE_BYTES: u64 = 64 << 20;
/// The probe's bounds; any values the layers accept would do.
const PROBE_ADDRESS_BYTES: u64 = 1 << 30;
const PROBE_CPU_SECONDS: u64 = 10;
/// The probe child's exit code per failed layer; 0 is every layer held, any other code (a
/// signal, [`FAIL`]) is [`Missing::Setup`].
const CODES: [(Missing, i32); 4] = [
    (Missing::UserNamespaces, 71),
    (Missing::Landlock, 72),
    (Missing::Seccomp, 73),
    (Missing::Setup, 74),
];

/// A failed step: its layer and its error.
type Failed = (Missing, io::Error);

fn at(layer: Missing) -> impl Fn(io::Error) -> Failed {
    move |error| (layer, error)
}

/// Everything allocated before [`apply`]: the ruleset, the tmp's fd and the BPF program. Both
/// fds close on drop.
pub struct Prepared {
    ruleset: RawFd,
    tmp: RawFd,
    program: Vec<libc::sock_filter>,
    address_bytes: u64,
    cpu_seconds: u64,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        for fd in [self.ruleset, self.tmp] {
            if fd >= 0 {
                // SAFETY: closing an fd this value owns.
                unsafe { libc::close(fd) };
            }
        }
    }
}

fn last() -> io::Error {
    io::Error::last_os_error()
}

/// The ruleset for `tmp` (the worker's cwd), the devices, `binary` and the spec's reads.
pub fn prepare(spec: &WorkerSpec, tmp: &Path, binary: Option<&Path>) -> io::Result<Prepared> {
    rules(spec, tmp, binary).map_err(|(_, error)| error)
}

fn rules(spec: &WorkerSpec, tmp: &Path, binary: Option<&Path>) -> Result<Prepared, Failed> {
    let mut prepared = Prepared {
        ruleset: landlock::create_ruleset().map_err(at(Missing::Landlock))?,
        tmp: -1,
        program: Vec::new(),
        address_bytes: spec.address_bytes,
        cpu_seconds: spec.cpu_seconds,
    };
    let ruleset = prepared.ruleset;
    prepared.tmp = open_rule(tmp, true).map_err(at(Missing::Setup))?;
    landlock::add_path_rule(ruleset, prepared.tmp, landlock::RW_JOB)
        .map_err(at(Missing::Landlock))?;
    let add = |path: &Path, access: u64| -> Result<(), Failed> {
        let fd = open_rule(path, false).map_err(at(Missing::Setup))?;
        let rc = landlock::add_path_rule(ruleset, fd, access);
        // SAFETY: closing the fd just used for the rule.
        unsafe { libc::close(fd) };
        rc.map_err(at(Missing::Landlock))
    };
    add(
        Path::new("/dev/null"),
        landlock::FS_READ_FILE | landlock::FS_WRITE_FILE,
    )?;
    add(Path::new("/dev/urandom"), landlock::FS_READ_FILE)?;
    for path in binary
        .into_iter()
        .chain(spec.reads.iter().map(|p| p.as_path()))
    {
        add(path, landlock::FS_READ_FILE)?;
    }
    prepared.program = seccomp::program();
    Ok(prepared)
}

/// Applies every layer to this single-threaded process (its cwd must be the tmp) and forks.
/// Returns in the worker; the calling process becomes the waiter and never returns. On an
/// error nothing is enforced past the layer it reached, and nothing has forked.
pub fn apply(prepared: &Prepared) -> io::Result<()> {
    steps(prepared).map_err(|(_, error)| error)
}

/// [`apply`]'s steps in order, each failure with its layer.
fn steps(prepared: &Prepared) -> Result<(), Failed> {
    validate_job(prepared.tmp).map_err(at(Missing::Setup))?;
    // SAFETY: getppid has no failure mode; captured before the unshare.
    let guard = unsafe { libc::getppid() };
    if landlock::abi_version().map_err(at(Missing::Landlock))? < 4 {
        return Err((Missing::Landlock, io::ErrorKind::Unsupported.into()));
    }
    prefer_oom_kill().map_err(at(Missing::Setup))?;
    let ns = libc::CLONE_NEWUSER | libc::CLONE_NEWNET | libc::CLONE_NEWIPC | libc::CLONE_NEWPID;
    // SAFETY: unshare only changes this process's namespaces.
    if unsafe { libc::unshare(ns) } != 0 {
        return Err((Missing::UserNamespaces, last()));
    }
    bound(prepared, guard).map_err(at(Missing::Setup))?;
    landlock::restrict_self(prepared.ruleset).map_err(at(Missing::Landlock))?;
    seccomp::install_program(&prepared.program).map_err(at(Missing::Seccomp))?;
    split().map_err(at(Missing::Setup))
}

/// The limits, the capability drop, PDEATHSIG while `guard` is still the parent, and
/// `no_new_privs`.
fn bound(prepared: &Prepared, guard: libc::pid_t) -> io::Result<()> {
    tighten(libc::RLIMIT_NPROC, NPROC)?;
    tighten(libc::RLIMIT_AS, prepared.address_bytes)?;
    tighten(libc::RLIMIT_NICE, 0)?;
    tighten(libc::RLIMIT_RTPRIO, 0)?;
    tighten(libc::RLIMIT_SIGPENDING, SIGPENDING)?;
    tighten(libc::RLIMIT_MEMLOCK, 0)?;
    let cpu = prepared.cpu_seconds;
    limits::tighten(Resource::Cpu, cpu, cpu.saturating_add(1))?;
    limits::tighten(Resource::FileSize, FILE_BYTES, FILE_BYTES)?;
    drop_caps()?;
    // SAFETY: prctl with scalar args; SIGKILL once the parent's spawning thread is gone.
    if unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) } != 0 {
        return Err(last());
    }
    // SAFETY: getppid has no failure mode.
    if unsafe { libc::getppid() } != guard {
        return Err(io::Error::from(io::ErrorKind::BrokenPipe));
    }
    set_no_new_privs()
}

/// The fork into the worker (pid 1) and its waiter. A pipe the waiter holds open tells the
/// worker, after it armed its own PDEATHSIG, whether the waiter is still there.
fn split() -> io::Result<()> {
    let mut pipe = [0 as RawFd; 2];
    // SAFETY: pipe2 fills the two fds.
    if unsafe { libc::pipe2(pipe.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(last());
    }
    let [read_end, write_end] = pipe;
    // SAFETY: fork; the child continues as the worker, the parent only waits.
    match unsafe { libc::fork() } {
        -1 => Err(last()),
        0 => {
            // SAFETY: closing the waiter's end; then scalar prctl and a non-blocking read.
            unsafe {
                libc::close(write_end);
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 {
                    libc::_exit(i32::from(FAIL));
                }
                let mut byte = 0u8;
                // EOF: the waiter already left (the race PDEATHSIG misses); EAGAIN: it waits.
                if libc::read(read_end, (&mut byte as *mut u8).cast(), 1) == 0 {
                    libc::_exit(i32::from(FAIL));
                }
                libc::close(read_end);
            }
            Ok(())
        }
        worker => {
            // SAFETY: the waiter keeps no stdio, so the spawning process sees EOF when the
            // worker closes it.
            unsafe {
                libc::close(read_end);
                for fd in 0..3 {
                    libc::close(fd);
                }
            }
            leave_as(worker)
        }
    }
}

/// Waits for `worker` and ends this process the same way: its exit code, or its signal again.
fn leave_as(worker: libc::pid_t) -> ! {
    loop {
        let mut status = 0;
        // SAFETY: a plain wait on the owned child.
        let got = unsafe { libc::waitpid(worker, &mut status, 0) };
        if got < 0 && last().raw_os_error() == Some(libc::EINTR) {
            continue;
        }
        // SAFETY: _exit and signal calls with scalars; the empty set is zeroed then emptied.
        unsafe {
            if got < 0 {
                libc::_exit(i32::from(FAIL));
            }
            if libc::WIFEXITED(status) {
                libc::_exit(libc::WEXITSTATUS(status));
            }
            if libc::WIFSIGNALED(status) {
                let signal = libc::WTERMSIG(status);
                let mut empty: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut empty);
                libc::sigprocmask(libc::SIG_SETMASK, &empty, std::ptr::null_mut());
                libc::signal(signal, libc::SIG_DFL);
                libc::kill(libc::getpid(), signal);
                libc::_exit(128 + signal);
            }
        }
    }
}

/// The probe: a forked child takes `tmp` as its cwd and applies the worker layers; the
/// worker (pid 1) exits 0 and its waiter passes that on. A failure names its layer: Landlock's
/// ABI first, so a kernel without it is not taken for a missing tmp.
pub fn probe(tmp: &Path) -> Result<(), Missing> {
    if !landlock::abi_version().is_ok_and(|abi| abi >= 4) {
        return Err(Missing::Landlock);
    }
    let spec = WorkerSpec {
        address_bytes: PROBE_ADDRESS_BYTES,
        cpu_seconds: PROBE_CPU_SECONDS,
        reads: Vec::new(),
    };
    let prepared = rules(&spec, tmp, None).map_err(|(layer, _)| layer)?;
    let dir =
        std::ffi::CString::new(tmp.as_os_str().as_encoded_bytes()).map_err(|_| Missing::Setup)?;
    // SAFETY: fork; the child makes only syscalls (`steps`) and `_exit`s.
    match unsafe { libc::fork() } {
        0 => unsafe {
            if libc::chdir(dir.as_ptr()) != 0 {
                libc::_exit(code(Missing::Setup));
            }
            match steps(&prepared) {
                Ok(()) => libc::_exit(0),
                Err((layer, _)) => libc::_exit(code(layer)),
            }
        },
        -1 => Err(Missing::Setup),
        child => decode(process::reap(child)),
    }
}

fn code(layer: Missing) -> i32 {
    let found = CODES.iter().find(|(known, _)| *known == layer);
    found.map_or(i32::from(FAIL), |&(_, code)| code)
}

fn decode(code: i32) -> Result<(), Missing> {
    if code == 0 {
        return Ok(());
    }
    let found = CODES.iter().find(|(_, known)| *known == code);
    Err(found.map_or(Missing::Setup, |&(layer, _)| layer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layer_has_its_own_exit_code_and_anything_else_is_setup() {
        assert_eq!(decode(0), Ok(()));
        for (layer, _) in CODES {
            assert_eq!(decode(code(layer)), Err(layer), "{layer:?}");
            assert_ne!(code(layer), i32::from(FAIL));
        }
        for other in [1, 70, 101, 128 + libc::SIGKILL, 128 + libc::SIGSYS] {
            assert_eq!(decode(other), Err(Missing::Setup), "{other}");
        }
        assert_eq!(code(Missing::Architecture), i32::from(FAIL));
    }
}
