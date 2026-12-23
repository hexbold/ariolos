//! Steps shared by the worker's layers: the `O_PATH` open behind a Landlock rule, the check
//! of the private working folder, tighten-only resource limits, the capability drop and
//! `no_new_privs`. Each makes only syscalls, so it may run after a fork.

use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::RawFd;
use std::path::Path;

use ariolos_process::limits::tightened;

pub(super) const FAIL: u8 = 70;
/// `_LINUX_CAPABILITY_VERSION_3` (libc does not export it).
const CAP_VERSION_3: u32 = 0x2008_0522;
pub(super) const NPROC: u64 = 64;
pub(super) const SIGPENDING: u64 = 64;

#[cfg(target_env = "gnu")]
pub(super) type Kind = libc::__rlimit_resource_t;
#[cfg(not(target_env = "gnu"))]
pub(super) type Kind = libc::c_int;

#[repr(C)]
struct CapHeader {
    version: u32,
    pid: libc::c_int,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct CapData {
    effective: u32,
    permitted: u32,
    inheritable: u32,
}

fn last() -> io::Error {
    io::Error::last_os_error()
}

fn denied() -> io::Error {
    io::Error::from(io::ErrorKind::PermissionDenied)
}

/// Opens `path` with `O_PATH|O_NOFOLLOW|O_CLOEXEC` (plus `O_DIRECTORY` for a tree); the fd
/// identifies an inode, so a later swap of the name cannot redirect the Landlock rule. A file
/// rule on a symlink is refused (`O_PATH|O_NOFOLLOW` would otherwise return the link itself), and
/// on a directory (Landlock would grant the right on the whole tree under it).
pub(super) fn open_rule(path: &Path, dir: bool) -> io::Result<RawFd> {
    let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| denied())?;
    let extra = if dir { libc::O_DIRECTORY } else { 0 };
    let flags = libc::O_PATH | libc::O_NOFOLLOW | libc::O_CLOEXEC | extra;
    // SAFETY: `c` is a valid NUL-terminated path for the call; O_PATH opens no stream.
    let fd = unsafe { libc::open(c.as_ptr(), flags) };
    if fd < 0 {
        return Err(last());
    }
    let refused = |st: libc::stat| {
        let kind = st.st_mode & libc::S_IFMT;
        kind == libc::S_IFLNK || (!dir && kind == libc::S_IFDIR)
    };
    if fstat(fd).map(refused) != Ok(false) {
        // SAFETY: closing the fd just opened.
        unsafe { libc::close(fd) };
        return Err(denied());
    }
    Ok(fd)
}

fn fstat(fd: RawFd) -> Result<libc::stat, i32> {
    // SAFETY: zeroed stat is valid; fstat fills it for the owned fd.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut st) } != 0 {
        return Err(last().raw_os_error().unwrap_or(0));
    }
    Ok(st)
}

/// The job fd must be the cwd, dev-owned and not group/other accessible (the private-job
/// guarantees, re-checked in-process so the window is closed before the rule takes effect).
pub(super) fn validate_job(job_fd: RawFd) -> io::Result<()> {
    let job = fstat(job_fd).map_err(|_| denied())?;
    let flags = libc::O_PATH | libc::O_DIRECTORY | libc::O_CLOEXEC;
    // SAFETY: a static NUL-terminated path; no allocation (this runs after a test's fork).
    let here_fd = unsafe { libc::open(c".".as_ptr(), flags) };
    if here_fd < 0 {
        return Err(last());
    }
    let here = fstat(here_fd);
    // SAFETY: closing the owned `.` fd.
    unsafe { libc::close(here_fd) };
    let here = here.map_err(|_| denied())?;
    // SAFETY: getuid has no failure mode.
    let ours = job.st_uid == unsafe { libc::getuid() };
    if job.st_dev != here.st_dev || job.st_ino != here.st_ino || !ours || job.st_mode & 0o077 != 0 {
        return Err(denied());
    }
    Ok(())
}

/// Tighten-only (`limits::tightened`): never raises an inherited soft or hard limit.
pub(super) fn tighten(resource: Kind, value: u64) -> io::Result<()> {
    let mut now = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes one rlimit into the valid `now`.
    if unsafe { libc::getrlimit(resource, &mut now) } != 0 {
        return Err(last());
    }
    let finite = |v: libc::rlim_t| (v != libc::RLIM_INFINITY).then_some(v);
    let (soft, hard) = tightened((finite(now.rlim_cur), finite(now.rlim_max)), value, value);
    let limit = libc::rlimit {
        rlim_cur: soft as libc::rlim_t,
        rlim_max: hard as libc::rlim_t,
    };
    // SAFETY: setrlimit reads the valid `limit`.
    if unsafe { libc::setrlimit(resource, &limit) } != 0 {
        return Err(last());
    }
    Ok(())
}

pub(super) fn drop_caps() -> io::Result<()> {
    let hdr = CapHeader {
        version: CAP_VERSION_3,
        pid: 0,
    };
    let data = [CapData {
        effective: 0,
        permitted: 0,
        inheritable: 0,
    }; 2];
    // SAFETY: both pointers are valid for the call; version 3 expects a [CapData; 2].
    if unsafe { libc::syscall(libc::SYS_capset, &hdr, data.as_ptr()) } != 0 {
        return Err(last());
    }
    let clear = libc::PR_CAP_AMBIENT_CLEAR_ALL as libc::c_ulong;
    // SAFETY: a plain prctl with scalar arguments.
    if unsafe { libc::prctl(libc::PR_CAP_AMBIENT, clear, 0, 0, 0) } != 0 {
        return Err(last());
    }
    Ok(())
}

/// `prctl(PR_SET_NO_NEW_PRIVS, 1)` (exposed so a per-layer test can set it before seccomp).
#[doc(hidden)]
pub fn set_no_new_privs() -> io::Result<()> {
    // SAFETY: a plain prctl with scalar arguments.
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
        return Err(last());
    }
    Ok(())
}
