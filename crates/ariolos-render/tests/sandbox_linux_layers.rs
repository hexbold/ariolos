//! Per-layer kernel tests: fork a child, apply ONE production builder, attempt the escape, and
//! assert the errno, so a multi-layer rule is not masked by the first layer. Each child makes
//! only raw libc calls and `_exit`s (no heap allocation after the fork), and any allocation —
//! the BPF program — happens in the parent. Safe on a shared host: nets reach only a 127.0.0.1
//! listener, files are the test's own. `cfg(all(linux, x86_64))`.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::ffi::CString;
use std::fs;
use std::net::TcpListener;
use std::os::unix::io::RawFd;
use std::path::Path;

use ariolos_render::sandbox::linux::{confine, landlock, seccomp};

fn errno() -> i32 {
    // SAFETY: a plain read of this thread's errno.
    unsafe { *libc::__errno_location() }
}

/// Runs `f` in a forked child and returns its `(return value, errno)`; `f` must make only raw
/// libc calls (no heap allocation) and must not panic.
fn in_child(f: impl FnOnce() -> (i64, i32)) -> (i64, i32) {
    let mut fds = [0 as RawFd; 2];
    // SAFETY: pipe2 fills the two fds (close-on-exec, so an exec cannot keep the write end).
    assert_eq!(unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) }, 0);
    let (r, w) = (fds[0], fds[1]);
    // SAFETY: fork; the child writes its result and exits.
    match unsafe { libc::fork() } {
        0 => {
            unsafe { libc::close(r) };
            let (ret, err) = f();
            let mut buf = [0u8; 16];
            buf[..8].copy_from_slice(&ret.to_ne_bytes());
            buf[8..].copy_from_slice(&(err as i64).to_ne_bytes());
            // SAFETY: a single write of the stack buffer, then exit.
            unsafe {
                libc::write(w, buf.as_ptr().cast(), 16);
                libc::_exit(0)
            };
        }
        -1 => panic!("fork failed"),
        child => {
            // SAFETY: closing the write end; reading the child's 16-byte result.
            unsafe { libc::close(w) };
            let mut buf = [0u8; 16];
            let mut got = 0usize;
            while got < 16 {
                let n = unsafe { libc::read(r, buf.as_mut_ptr().add(got).cast(), 16 - got) };
                if n <= 0 {
                    break;
                }
                got += n as usize;
            }
            let mut status = 0;
            unsafe {
                libc::close(r);
                libc::waitpid(child, &mut status, 0);
            }
            let ret = i64::from_ne_bytes(buf[..8].try_into().unwrap());
            let err = i64::from_ne_bytes(buf[8..].try_into().unwrap()) as i32;
            (ret, err)
        }
    }
}

/// A `sockaddr_in` for `127.0.0.1:port`.
fn loopback(port: u16) -> libc::sockaddr_in {
    libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: port.to_be(),
        sin_addr: libc::in_addr {
            s_addr: u32::from_ne_bytes([127, 0, 0, 1]),
        },
        sin_zero: [0; 8],
    }
}

/// A raw `connect(AF_INET, 127.0.0.1:port)`; returns `(rc, errno)`.
fn connect_tcp(port: u16) -> (i64, i32) {
    // SAFETY: a plain socket; -1 is handled by the caller via errno.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return (fd as i64, errno());
    }
    let addr = loopback(port);
    // SAFETY: `addr` is a valid sockaddr_in of the given length.
    let rc = unsafe {
        libc::connect(
            fd,
            (&addr as *const libc::sockaddr_in).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        )
    };
    let err = errno();
    unsafe { libc::close(fd) };
    (rc as i64, err)
}

#[test]
fn production_ruleset_creates_and_abi_is_at_least_4() {
    assert!(landlock::abi_version().unwrap() >= 4);
    let fd = landlock::create_ruleset().expect("ABI-4 ruleset (IOCTL_DEV not handled) must create");
    assert!(fd >= 0);
    // SAFETY: closing the owned ruleset fd.
    unsafe { libc::close(fd) };
}

#[test]
fn no_new_privs_sets_the_flag() {
    let (ret, _) = in_child(|| {
        if confine::set_no_new_privs().is_err() {
            return (-1, errno());
        }
        // SAFETY: PR_GET_NO_NEW_PRIVS requires arg2..5 == 0.
        (
            unsafe { libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) } as i64,
            0,
        )
    });
    assert_eq!(ret, 1);
}

#[test]
fn seccomp_denies_socket_and_new_namespace_clone() {
    let program = seccomp::program();
    let socket = in_child(|| {
        if confine::set_no_new_privs().is_err() || seccomp::install_program(&program).is_err() {
            return (0, 0);
        }
        // SAFETY: socket under the installed filter → EPERM.
        let r = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
        (r as i64, errno())
    });
    assert!(socket.0 < 0 && socket.1 == libc::EPERM, "socket {socket:?}");
    // clone with a namespace bit, outside the userns (AppArmor does not mask it here).
    let clone = in_child(|| {
        if confine::set_no_new_privs().is_err() || seccomp::install_program(&program).is_err() {
            return (0, 0);
        }
        // SAFETY: the arg-0 clone rule denies the namespace bit before the kernel acts.
        let r = unsafe {
            libc::syscall(
                libc::SYS_clone,
                (libc::CLONE_NEWUSER | libc::SIGCHLD) as libc::c_long,
                0,
                0,
                0,
                0,
            )
        };
        (r, errno())
    });
    assert!(clone.0 < 0 && clone.1 == libc::EPERM, "clone {clone:?}");
}

#[test]
fn net_namespace_blocks_tcp() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (rc, err) = in_child(|| {
        // SAFETY: a fresh user+net namespace; the new netns holds only a down `lo`.
        if unsafe { libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET) } != 0 {
            return (0, 0);
        }
        connect_tcp(port)
    });
    assert!(
        rc < 0 && err == libc::ENETUNREACH,
        "connect {rc} errno {err}"
    );
}

#[test]
fn landlock_net_denies_tcp_connect() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (rc, err) = in_child(|| {
        if confine::set_no_new_privs().is_err() {
            return (0, 0);
        }
        let ruleset = match landlock::create_ruleset() {
            Ok(fd) => fd,
            Err(_) => return (0, 0),
        };
        // Handles CONNECT_TCP with no net rule → every TCP connect is denied.
        if landlock::restrict_self(ruleset).is_err() {
            return (0, 0);
        }
        connect_tcp(port)
    });
    assert!(rc < 0 && err == libc::EACCES, "connect {rc} errno {err}");
}

#[test]
fn landlock_fs_denies_outside_and_allows_inside() {
    let dir = scratch("fs");
    fs::write(dir.join("inside"), "ok").unwrap();
    let outside = dir.parent().unwrap().join(format!(
        "outside-{}-{}",
        std::process::id(),
        dir.file_name().unwrap().to_str().unwrap()
    ));
    fs::write(&outside, "secret").unwrap();
    let inside_c = CString::new(dir.join("inside").to_str().unwrap()).unwrap();
    let outside_c = CString::new(outside.to_str().unwrap()).unwrap();
    let dir_c = CString::new(dir.to_str().unwrap()).unwrap();

    let restrict = move || -> bool {
        if confine::set_no_new_privs().is_err() {
            return false;
        }
        let ruleset = match landlock::create_ruleset() {
            Ok(fd) => fd,
            Err(_) => return false,
        };
        // SAFETY: an O_PATH dir fd for the RO grant.
        let dfd = unsafe {
            libc::open(
                dir_c.as_ptr(),
                libc::O_PATH | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        };
        if dfd < 0 || landlock::add_path_rule(ruleset, dfd, landlock::RO_TREE).is_err() {
            return false;
        }
        unsafe { libc::close(dfd) };
        landlock::restrict_self(ruleset).is_ok()
    };

    let inside = in_child(|| {
        if !restrict() {
            return (-1, 0);
        }
        // SAFETY: reading a file under the granted dir must succeed.
        let fd = unsafe { libc::open(inside_c.as_ptr(), libc::O_RDONLY) };
        (fd as i64, errno())
    });
    assert!(inside.0 >= 0, "inside open {inside:?}");

    let outside_res = in_child(|| {
        if !restrict() {
            return (0, 0);
        }
        // SAFETY: reading a file outside the granted dir must be denied.
        let fd = unsafe { libc::open(outside_c.as_ptr(), libc::O_RDONLY) };
        (fd as i64, errno())
    });
    assert!(
        outside_res.0 < 0 && outside_res.1 == libc::EACCES,
        "outside open {outside_res:?}"
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_file(&outside);
}

/// Waits for a forked child that installs only the filter and makes `call`; returns the signal
/// that killed it (0 if it exited).
fn killed_by(call: impl FnOnce()) -> i32 {
    let program = seccomp::program();
    // SAFETY: fork; the child installs the filter, makes the call and exits if it survives.
    match unsafe { libc::fork() } {
        0 => {
            if confine::set_no_new_privs().is_err() || seccomp::install_program(&program).is_err() {
                unsafe { libc::_exit(1) };
            }
            call();
            unsafe { libc::_exit(0) }
        }
        -1 => panic!("fork failed"),
        child => {
            let mut status = 0;
            // SAFETY: a plain wait on the owned child.
            unsafe { libc::waitpid(child, &mut status, 0) };
            if libc::WIFSIGNALED(status) {
                libc::WTERMSIG(status)
            } else {
                0
            }
        }
    }
}

#[test]
fn x32_and_foreign_arch_syscalls_kill_the_process() {
    // getpid through the x32 ABI (nr | 0x40000000).
    let x32 = killed_by(|| unsafe {
        libc::syscall(0x4000_0000 | libc::SYS_getpid);
    });
    assert_eq!(x32, libc::SIGSYS, "x32 syscall");
    // getpid through the i386 ABI (`int 0x80`, eax = 20): AUDIT_ARCH_I386 is not x86_64. This
    // assumes IA32 emulation is on; without it the call faults (SIGSEGV) before the filter.
    let i386 = killed_by(|| unsafe {
        let mut eax: u32 = 20;
        std::arch::asm!("int 0x80", inout("eax") eax, options(nostack));
        let _ = eax;
    });
    assert_eq!(i386, libc::SIGSYS, "i386 syscall");
}

/// The ioctl/fcntl argument rules under the filter alone, on the test's own file (so neither
/// ownership nor Landlock refuses): every table request is EPERM, while the neighbours
/// (`FS_IOC_GETFLAGS`, `F_GETFD`, a read lock) still reach the kernel.
#[test]
fn seccomp_denies_the_inode_attribute_requests_and_nothing_next_to_them() {
    let dir = scratch("ioctl");
    let file = dir.join("own");
    fs::write(&file, "x").unwrap();
    let file_c = CString::new(file.to_str().unwrap()).unwrap();
    let program = seccomp::program();
    let table = seccomp::arg1_deny_table();
    let (step, err) = in_child(|| {
        // SAFETY: the test's own file, read-only; then only the filter.
        let fd = unsafe { libc::open(file_c.as_ptr(), libc::O_RDONLY) };
        if fd < 0 || confine::set_no_new_privs().is_err() {
            return (1, errno());
        }
        if seccomp::install_program(&program).is_err() {
            return (2, errno());
        }
        let mut flags = [0u8; 128];
        let hint: u64 = 2;
        // SAFETY: a zeroed flock is valid; only l_type is set.
        let mut lock: libc::flock = unsafe { std::mem::zeroed() };
        lock.l_type = libc::F_RDLCK as libc::c_short;
        // SAFETY: requests on the owned fd with valid buffers.
        unsafe {
            if libc::ioctl(fd, libc::FS_IOC_GETFLAGS, flags.as_mut_ptr()) != 0 {
                return (3, errno());
            }
            if libc::fcntl(fd, libc::F_GETFD) < 0 || libc::fcntl(fd, libc::F_SETLK, &lock) != 0 {
                return (4, errno());
            }
            for (i, &req) in table[0].1.iter().enumerate() {
                let r = libc::ioctl(fd, req as libc::c_ulong, flags.as_mut_ptr());
                if r >= 0 || errno() != libc::EPERM {
                    return (10 + i as i64, errno());
                }
            }
            let lease = libc::fcntl(fd, libc::F_SETLEASE, libc::F_RDLCK);
            if lease >= 0 || errno() != libc::EPERM {
                return (5, errno());
            }
            let set_hint = libc::fcntl(fd, 1036, &hint);
            if set_hint >= 0 || errno() != libc::EPERM {
                return (6, errno());
            }
        }
        (-1, 0)
    });
    assert_eq!(table[1].1, [libc::F_SETLEASE as u32, 1036]);
    assert_eq!((step, err), (-1, 0), "step {step} errno {err}");
    let _ = fs::remove_dir_all(&dir);
}

/// Kernel AIO draws on one host-wide event pool. Unfiltered, `io_setup(1)` succeeds here (the
/// control, destroyed at once); under the filter alone it is EPERM. (`aio-nr` is no evidence:
/// under sysbox-fs `/proc/sys` reads 0 with live contexts.)
#[test]
fn seccomp_denies_kernel_aio() {
    let program = seccomp::program();
    let setup = |filtered: bool| {
        in_child(|| {
            if filtered
                && (confine::set_no_new_privs().is_err()
                    || seccomp::install_program(&program).is_err())
            {
                return (1, errno());
            }
            let mut ctx: libc::c_ulong = 0;
            // SAFETY: io_setup writes the context id; a created context is destroyed at once.
            let r = unsafe { libc::syscall(libc::SYS_io_setup, 1, &mut ctx) };
            let e = errno();
            if r == 0 {
                unsafe { libc::syscall(libc::SYS_io_destroy, ctx) };
            }
            (r, e)
        })
    };
    assert_eq!(setup(false).0, 0, "unfiltered control");
    assert_eq!(setup(true), (-1, libc::EPERM));
}

fn scratch(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "layers-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p.canonicalize().unwrap()
}
