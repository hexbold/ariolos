//! The score workers' layers at the crate's level: the probe passes on this host for a private
//! tmp only, and names a bad tmp as a setup step, no kernel layer (`check`); `prepare` refuses
//! a read that is missing, a folder or a link; and in a forked child `apply` returns in pid 1
//! of a new pid namespace with its spec's bounds, while the waiter ends with the worker's exit
//! code or death signal; as pid 1 an `abort()` ends as a fault and a busy worker dies at its
//! CPU limit's SIGKILL. The CLI's `score_confine.rs` runs the real binary. Each child makes
//! only raw libc calls after the fork; core files are off.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::ffi::CString;
use std::fs::{self, DirBuilder};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, DirBuilderExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ariolos_render::sandbox::linux::worker::{apply, prepare, Prepared};
use ariolos_render::sandbox::worker::{available, check, Missing, WorkerSpec};

struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Root {
    fn new(tag: &str) -> Root {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("worker-{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Root(root.canonicalize().unwrap())
    }

    fn dir(&self, name: &str, mode: u32) -> PathBuf {
        let dir = self.0.join(name);
        DirBuilder::new().mode(mode).create(&dir).unwrap();
        dir
    }
}

fn spec(reads: Vec<PathBuf>) -> WorkerSpec {
    WorkerSpec {
        address_bytes: 1 << 30,
        cpu_seconds: 7,
        reads,
    }
}

/// `f` runs in the worker that `apply` returns in, inside a child forked with `tmp` as its cwd;
/// the child's wait status comes back.
fn confined(prepared: &Prepared, tmp: &Path, f: fn() -> i32) -> libc::c_int {
    let dir = CString::new(tmp.as_os_str().as_bytes()).unwrap();
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: fork; the child makes only syscalls and `_exit`s.
    match unsafe { libc::fork() } {
        0 => unsafe {
            if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0 || libc::chdir(dir.as_ptr()) != 0 {
                libc::_exit(90);
            }
            match apply(prepared) {
                Ok(()) => libc::_exit(f()),
                Err(_) => libc::_exit(91),
            }
        },
        -1 => panic!("fork failed"),
        child => {
            let mut status = 0;
            // SAFETY: a plain wait on the owned child.
            assert_eq!(unsafe { libc::waitpid(child, &mut status, 0) }, child);
            status
        }
    }
}

#[test]
fn the_probe_passes_for_a_private_tmp_only() {
    let root = Root::new("probe");
    assert!(available(&root.dir("private", 0o700)));
    assert!(!available(&root.dir("open", 0o755)));
    assert!(!available(&root.0.join("missing")));
}

#[test]
fn the_probe_names_a_bad_tmp_as_setup() {
    let root = Root::new("check");
    assert_eq!(check(&root.dir("private", 0o700)), Ok(()));
    assert_eq!(check(&root.dir("open", 0o755)), Err(Missing::Setup));
    assert_eq!(check(&root.0.join("missing")), Err(Missing::Setup));
}

#[test]
fn prepare_refuses_a_read_that_is_missing_a_folder_or_a_link() {
    let root = Root::new("reads");
    let tmp = root.dir("tmp", 0o700);
    let file = root.0.join("file");
    fs::write(&file, "x").unwrap();
    symlink(&file, root.0.join("link")).unwrap();
    assert!(prepare(&spec(vec![file]), &tmp, None).is_ok());
    for bad in ["missing", "tmp", "link"] {
        let refused = prepare(&spec(vec![root.0.join(bad)]), &tmp, None);
        assert!(refused.is_err(), "{bad}");
    }
}

fn limit(resource: libc::__rlimit_resource_t) -> (u64, u64) {
    let mut now = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes into `now`.
    unsafe { libc::getrlimit(resource, &mut now) };
    (now.rlim_cur, now.rlim_max)
}

#[test]
fn the_worker_is_pid_one_with_its_bounds_and_the_waiter_ends_as_it_did() {
    let root = Root::new("apply");
    let tmp = root.dir("tmp", 0o700);
    let prepared = prepare(&spec(Vec::new()), &tmp, None).unwrap();
    let worker = || {
        // SAFETY: getpid and prctl take no pointers.
        let (pid, nnp) = unsafe {
            (
                libc::getpid(),
                libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0),
            )
        };
        // One bit per miss, so a failure names its check.
        let misses = [
            pid != 1,
            nnp != 1,
            limit(libc::RLIMIT_AS) != (1 << 30, 1 << 30),
            limit(libc::RLIMIT_CPU) != (7, 8),
            limit(libc::RLIMIT_NPROC) != (64, 64),
        ];
        let code = misses
            .iter()
            .enumerate()
            .map(|(n, &miss)| i32::from(miss) << n);
        42 + code.sum::<i32>()
    };
    let status = confined(&prepared, &tmp, worker);
    assert!(
        libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 42,
        "{status:#x}"
    );
    // A fault kills even pid 1 (the kernel forces it); the waiter dies of the same signal.
    let fault = || {
        let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
        // SAFETY: a deliberate write to an inaccessible page, so the kernel sends SIGSEGV.
        unsafe {
            let page = libc::mmap(std::ptr::null_mut(), 4096, libc::PROT_NONE, flags, -1, 0);
            if page == libc::MAP_FAILED {
                return 2;
            }
            page.cast::<u8>().write_volatile(1);
        }
        0
    };
    let status = confined(&prepared, &tmp, fault);
    assert!(libc::WIFSIGNALED(status), "{status:#x}");
    assert_eq!(libc::WTERMSIG(status), libc::SIGSEGV);
    assert_eq!(fs::read_dir(&tmp).unwrap().count(), 0);
}

/// pid 1 ignores a signal from its own namespace that it has no handler for: its own SIGABRT,
/// so an `abort()` ends in glibc's fault instruction (SIGSEGV), and `RLIMIT_CPU`'s SIGXCPU, so a
/// busy worker runs on to the hard limit a second later and dies by SIGKILL. The waiter ends the
/// same way each time.
#[test]
fn an_abort_ends_as_a_fault_and_a_busy_worker_by_its_cpu_limit() {
    let root = Root::new("ends");
    let tmp = root.dir("tmp", 0o700);
    let prepared = prepare(&spec(Vec::new()), &tmp, None).unwrap();
    let abort = || -> i32 {
        // SAFETY: a deliberate abort in the forked worker.
        unsafe { libc::abort() }
    };
    let status = confined(&prepared, &tmp, abort);
    assert!(libc::WIFSIGNALED(status), "{status:#x}");
    assert_eq!(libc::WTERMSIG(status), libc::SIGSEGV);
    let one_second = WorkerSpec {
        cpu_seconds: 1,
        ..spec(Vec::new())
    };
    let prepared = prepare(&one_second, &tmp, None).unwrap();
    let busy = || {
        let seconds = || {
            let mut now = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            // SAFETY: clock_gettime writes into `now`.
            unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
            now.tv_sec
        };
        // Bounded, so a limit that never fires ends the loop as exit 3.
        let start = seconds();
        while seconds() - start < 30 {}
        3
    };
    let started = Instant::now();
    let status = confined(&prepared, &tmp, busy);
    assert!(libc::WIFSIGNALED(status), "{status:#x}");
    assert_eq!(libc::WTERMSIG(status), libc::SIGKILL);
    let took = started.elapsed();
    assert!(took < Duration::from_secs(20), "{took:?}");
    assert_eq!(fs::read_dir(&tmp).unwrap().count(), 0);
}
