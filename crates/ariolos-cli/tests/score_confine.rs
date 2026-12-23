//! `ariolos score …` when its caller asks for confinement through the worker's environment:
//! the marked worker answers byte for byte what an unmarked one answers, in every mode. On
//! Linux it is a waiter and a pid-1 child under a seccomp filter of its own (one more than this
//! test runs under), `no_new_privs` and its own namespaces; it reads a file only when the spec
//! names it; it refuses to run unconfined when it cannot confine itself; and a group kill or
//! the waiter's death leaves no worker. Only processes this test spawned (in their own process
//! groups) are signalled. macOS checks resource limits without applying a sandbox.
#![cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64")))]

mod support;

use std::ffi::OsString;
use std::fs::{self, DirBuilder};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Child;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use ariolos_render::sandbox::worker::LIMITS_MARKER as RUN_MARKER;
use ariolos_render::sandbox::worker::{WorkerSpec, FAILED, MARKER};
#[cfg(target_os = "linux")]
const RUN_MARKER: &str = MARKER;

const ARIOLOS: &str = env!("CARGO_BIN_EXE_ariolos");
#[cfg(target_os = "linux")]
const REFUSAL: &[u8] = b"worker sandbox: the worker could not be confined\n";
#[cfg(target_os = "macos")]
const REFUSAL: &[u8] = b"score worker: resource limits unavailable\n";
const MODES: [&[&str]; 10] = [
    &["score", "parse", "--parts"],
    &["score", "parse", "--slices"],
    &["score", "check", "--ly"],
    &["score", "engrave", "--ly"],
    &["score", "engrave", "--ly", "--check"],
    &["score", "midi", "--ly", "--json"],
    &["score", "musicxml", "--ly"],
    &["score", "mscz", "--ly"],
    &["score", "pdf", "--ly"],
    &["score", "import", "--ly"],
];

/// A private 0700 tmp, removed on drop.
struct Tmp(PathBuf);

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

fn tmp(tag: &str) -> Tmp {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("score-confine-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let dir = root.canonicalize().unwrap().join("tmp");
    DirBuilder::new().mode(0o700).create(&dir).unwrap();
    Tmp(dir)
}

fn marker(reads: &[PathBuf]) -> OsString {
    let spec = WorkerSpec {
        address_bytes: 1 << 30,
        cpu_seconds: 60,
        reads: reads.to_vec(),
    };
    spec.encode().unwrap()
}

/// `argv` in `cwd` with a worker's environment, plus `marker` when given.
fn worker(argv: &[&str], cwd: &Path, marker: Option<&OsString>) -> Command {
    let mut command = Command::new(ARIOLOS);
    command
        .args(argv)
        .current_dir(cwd)
        .env_clear()
        .envs([
            ("LANG", "C"),
            ("LC_ALL", "C"),
            ("ARIOLOS_PARENT_WATCH", "1"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    if let Some(value) = marker {
        command.env(RUN_MARKER, value);
    }
    command
}

fn run(mut command: Command, input: &[u8]) -> Output {
    let mut child = command.spawn().unwrap();
    if let Err(error) = child.stdin.take().unwrap().write_all(input) {
        // A worker may refuse confinement before reading any input.
        assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
    }
    child.wait_with_output().unwrap()
}

fn piece() -> Vec<u8> {
    support::DUO.as_bytes().to_vec()
}

#[cfg(target_os = "linux")]
fn status_line(pid: u32, key: &str) -> String {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
    let line = status.lines().find(|line| line.starts_with(key));
    line.unwrap_or_default().to_owned()
}

#[cfg(target_os = "linux")]
/// The waiter's one child, once it forked (within 5 s).
fn worker_of(waiter: &Child) -> u32 {
    let pid = waiter.id();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let children = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"));
        let found: Vec<u32> = (children.unwrap_or_default().split_whitespace())
            .map(|child| child.parse().unwrap())
            .collect();
        if let [child] = found[..] {
            return child;
        }
        assert!(Instant::now() < deadline, "the waiter {pid} never forked");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(target_os = "linux")]
fn gone(pid: u32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Path::new(&format!("/proc/{pid}")).exists() {
        let state = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        if state.split_whitespace().nth(2) == Some("Z") || Instant::now() > deadline {
            return state.split_whitespace().nth(2) == Some("Z");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

#[test]
fn a_marked_worker_answers_byte_for_byte_what_an_unmarked_one_answers() {
    let source = piece();
    let t = tmp("same");
    let value = marker(&[]);
    for argv in MODES {
        let plain = run(worker(argv, &t.0, None), &source);
        let confined = run(worker(argv, &t.0, Some(&value)), &source);
        assert_eq!(plain.status.code(), Some(0), "{argv:?}");
        assert!(!plain.stdout.is_empty(), "{argv:?}");
        assert_eq!(
            confined.status, plain.status,
            "{argv:?}: {:?}",
            confined.stderr
        );
        assert!(
            confined.stdout == plain.stdout,
            "stdout changed for {argv:?}"
        );
        assert_eq!(confined.stderr, plain.stderr, "{argv:?}");
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 0, "{argv:?} wrote");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_waiting_worker_is_a_waiter_and_a_pid_one_child_under_every_layer() {
    let t = tmp("layers");
    let mut waiter = worker(&["score", "check", "--ly"], &t.0, Some(&marker(&[])))
        .spawn()
        .unwrap();
    let child = worker_of(&waiter);
    // A shell here may run every process under a filter already: the worker's own is one more.
    let filters = |pid: u32| -> u32 {
        let line = status_line(pid, "Seccomp_filters:");
        line.rsplit('\t').next().unwrap().parse().unwrap()
    };
    let inherited = filters(std::process::id());
    for pid in [waiter.id(), child] {
        assert_eq!(status_line(pid, "Seccomp:"), "Seccomp:\t2", "{pid}");
        assert_eq!(filters(pid), inherited + 1, "{pid}");
        assert_eq!(status_line(pid, "NoNewPrivs:"), "NoNewPrivs:\t1", "{pid}");
        assert_eq!(status_line(pid, "CapEff:"), "CapEff:\t0000000000000000");
        for ns in ["net", "user", "ipc"] {
            let theirs = fs::read_link(format!("/proc/{pid}/ns/{ns}")).unwrap();
            assert_ne!(
                theirs,
                fs::read_link(format!("/proc/self/ns/{ns}")).unwrap()
            );
        }
    }
    let nspid = status_line(child, "NSpid:");
    assert_eq!(nspid, format!("NSpid:\t{child}\t1"));
    let limits = fs::read_to_string(format!("/proc/{child}/limits")).unwrap();
    let row = |name: &str| {
        let line = limits.lines().find(|line| line.starts_with(name)).unwrap();
        line.split_whitespace()
            .rev()
            .skip(1)
            .take(2)
            .collect::<Vec<_>>()
    };
    assert_eq!(row("Max address space"), ["1073741824", "1073741824"]);
    assert_eq!(row("Max cpu time"), ["61", "60"]);
    drop(waiter.stdin.take());
    let output = waiter.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stdout.starts_with(b"{"), "{output:?}");
    assert!(gone(child));
}

#[test]
fn an_invalid_worker_policy_is_refused_before_input() {
    let t = tmp("refuse");
    let source = piece();
    let open = t.0.parent().unwrap().join("open");
    DirBuilder::new().mode(0o755).create(&open).unwrap();
    let missing = t.0.join("missing.midi");
    let cases = [
        (open.as_path(), marker(&[])),
        (t.0.as_path(), OsString::from("as=1")),
        (t.0.as_path(), OsString::from("as=1\tcpu=1\tread=relative")),
        (t.0.as_path(), marker(&[missing])),
        (t.0.as_path(), marker(std::slice::from_ref(&t.0))),
    ];
    for (cwd, value) in cases {
        let output = run(
            worker(&["score", "check", "--ly"], cwd, Some(&value)),
            &source,
        );
        assert_eq!(output.status.code(), Some(i32::from(FAILED)), "{value:?}");
        assert_eq!(
            (&output.stdout[..], &output.stderr[..]),
            (&b""[..], REFUSAL)
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_marked_importer_reads_the_check_file_only_when_the_spec_names_it() {
    let t = tmp("reads");
    let source = piece();
    let midi = run(worker(&["score", "midi", "--ly"], &t.0, None), &source);
    assert_eq!(midi.status.code(), Some(0));
    let file = t.0.parent().unwrap().join("check.midi");
    fs::write(&file, &midi.stdout).unwrap();
    let path = file.to_str().unwrap();
    let argv = ["score", "import", "--midi", "--check-midi", path];
    let plain = run(worker(&argv, &t.0, None), &midi.stdout);
    let granted = run(
        worker(&argv, &t.0, Some(&marker(std::slice::from_ref(&file)))),
        &midi.stdout,
    );
    assert_eq!(plain.status.code(), Some(0), "{plain:?}");
    assert_eq!(
        (granted.status, &granted.stdout),
        (plain.status, &plain.stdout)
    );
    let denied = run(worker(&argv, &t.0, Some(&marker(&[]))), &midi.stdout);
    assert_ne!(
        (denied.status, &denied.stdout),
        (plain.status, &plain.stdout)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_group_kill_or_the_waiters_death_leaves_no_worker() {
    let t = tmp("kill");
    for whole_group in [true, false] {
        let mut waiter = worker(&["score", "check", "--ly"], &t.0, Some(&marker(&[])))
            .spawn()
            .unwrap();
        let child = worker_of(&waiter);
        let target = if whole_group {
            -(waiter.id() as i32)
        } else {
            waiter.id() as i32
        };
        // SAFETY: SIGKILL to the process group this test just spawned (or its leader only).
        assert_eq!(unsafe { libc::kill(target, libc::SIGKILL) }, 0);
        let status = waiter.wait().unwrap();
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&status),
            Some(9)
        );
        assert!(gone(child), "the worker {child} outlived its waiter");
    }
}

#[test]
fn import_modes_keep_their_replies_for_valid_and_malformed_input() {
    let t = tmp("import");
    let value = marker(&[]);
    let xml = support::TRIO_XML;
    let midi = run(worker(&["score", "midi", "--ly"], &t.0, None), &piece());
    assert!(midi.status.success());
    let nested = format!(
        "<score-partwise>{}{}</score-partwise>",
        "<x>".repeat(512),
        "</x>".repeat(512)
    );
    for (mode, input, valid) in [
        ("--sniff", xml, true),
        ("--musicxml", xml, true),
        ("--midi", &midi.stdout, true),
        ("--catalogue", &[][..], true),
        ("--musicxml", &b"<broken"[..], false),
        ("--musicxml", nested.as_bytes(), false),
        ("--midi", &b"MThd"[..], false),
    ] {
        let argv = ["score", "import", mode];
        let plain = run(worker(&argv, &t.0, None), input);
        let confined = run(worker(&argv, &t.0, Some(&value)), input);
        assert!(plain.status.code().is_some(), "{mode}");
        assert_eq!(plain.status.success(), valid, "{mode}: {:?}", plain.status);
        assert_eq!(
            confined.status, plain.status,
            "{mode}: {:?}",
            confined.stderr
        );
        assert!(confined.stdout == plain.stdout, "stdout changed for {mode}");
        assert_eq!(confined.stderr, plain.stderr, "{mode}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_limits_do_not_imply_a_sandbox() {
    use ariolos_process::limits::{self, Resource};
    const CHILD: &str = "ARIOLOS_TEST_SCORE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        ariolos_render::sandbox::worker::enter();
        assert_eq!(limits::current(Resource::Core).unwrap(), (Some(0), Some(0)));
        let (soft, hard) = limits::current(Resource::Cpu).unwrap();
        assert!(soft.unwrap() <= 60 && hard.unwrap() <= 61);
        assert_eq!(fs::read("fixture").unwrap(), b"private");
        println!("bounded child completed");
        return;
    }
    let t = tmp("limits");
    fs::write(t.0.join("fixture"), b"private").unwrap();
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "macos_limits_do_not_imply_a_sandbox",
            "--nocapture",
            "--test-threads=1",
        ])
        .env_clear()
        .env(CHILD, "1")
        .env(RUN_MARKER, marker(&[]))
        .env("ARIOLOS_PARENT_WATCH", "1")
        .current_dir(&t.0)
        .output()
        .unwrap();
    assert!(child.status.success(), "{child:?}");
    assert!(
        String::from_utf8_lossy(&child.stdout).contains("bounded child completed"),
        "{child:?}"
    );
    // An explicit request for Linux confinement must still fail closed.
    let mut command = worker(&["score", "check", "--ly"], &t.0, None);
    command.env(MARKER, marker(&[]));
    assert_eq!(
        run(command, &piece()).status.code(),
        Some(i32::from(FAILED))
    );
}
