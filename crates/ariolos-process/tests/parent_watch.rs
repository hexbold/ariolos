//! The parent watch (src/parent.rs): a watched process keeps running while its parent
//! lives; once the parent is killed it ends its whole group within an interval when it leads
//! one, else only itself. Each case starts this test binary again as the watched process, behind
//! a shell in a process group the test creates, and signals only that shell and the pids the
//! watched process reported.
#![cfg(unix)]

use std::env;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use ariolos_process::parent;

const ROLE: &str = "ARIOLOS_PARENT_WATCH_TEST_ROLE";
const REPORT: &str = "ARIOLOS_PARENT_WATCH_TEST_REPORT";
const EVERY: Duration = Duration::from_millis(100);

/// The watched process of the cases below: with `leader` it leads a session of its own, as a
/// score worker does; it starts a `sleep` in its group and reports both pids. A no-op as a test.
#[test]
fn watched() {
    let (Some(role), Some(report)) = (env::var_os(ROLE), env::var_os(REPORT)) else {
        return;
    };
    if role == "leader" {
        // SAFETY: setsid only moves this process into a new session and group.
        assert_ne!(unsafe { libc::setsid() }, -1);
    }
    let mut member = Command::new("/bin/sleep")
        .arg("30")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    parent::watch(EVERY).unwrap();
    let report = PathBuf::from(report);
    let partial = report.with_extension("partial");
    fs::write(&partial, format!("{} {}", process::id(), member.id())).unwrap();
    fs::rename(&partial, &report).unwrap();
    // The watch or the case ends this process before the member's 30 s.
    let _ = member.wait();
}

struct Case {
    shell: Child,
    worker: i32,
    member: i32,
    /// The two processes' start times and arguments, as `ps` reported them at the start.
    identities: [Option<String>; 2],
    dir: PathBuf,
}

impl Case {
    fn start(role: &str) -> Case {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("parent-watch-{role}-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let report = dir.join("report");
        let shell = Command::new("/bin/sh")
            .args([
                "-c",
                "\"$0\" --exact watched --nocapture --test-threads=1 & wait",
            ])
            .arg(env::current_exe().unwrap())
            .env(ROLE, role)
            .env(REPORT, &report)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let started = Instant::now();
        while !report.exists() {
            assert!(started.elapsed() < Duration::from_secs(20), "no report");
            thread::sleep(Duration::from_millis(20));
        }
        let text = fs::read_to_string(&report).unwrap();
        let (worker, member) = text.split_once(' ').unwrap();
        let (worker, member) = (worker.parse().unwrap(), member.parse().unwrap());
        Case {
            shell,
            worker,
            member,
            identities: [identity(worker), identity(member)],
            dir,
        }
    }

    /// The parent dies by SIGKILL.
    fn kill_parent(&mut self) {
        self.shell.kill().unwrap();
        self.shell.wait().unwrap();
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = self.shell.kill();
        let _ = self.shell.wait();
        for (pid, recorded) in [self.worker, self.member].iter().zip(&self.identities) {
            if recorded.is_some() && identity(*pid) == *recorded && running(*pid) {
                // SAFETY: signals one process this case started, while its pid still names it.
                unsafe { libc::kill(*pid, libc::SIGKILL) };
            }
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The start time and arguments of a running `pid`, which a reused pid does not share.
fn identity(pid: i32) -> Option<String> {
    let output = Command::new("/bin/ps")
        .args(["-o", "lstart=,args=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let found = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!found.is_empty()).then_some(found)
}

/// Alive and not a zombie.
fn running(pid: i32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return false;
        };
        let state = stat.rsplit_once(')').map(|(_, rest)| rest.trim_start());
        !matches!(
            state.and_then(|rest| rest.chars().next()),
            Some('Z' | 'X') | None
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        let output = Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        !state.is_empty() && !state.starts_with('Z')
    }
}

fn gone_within(pid: i32, limit: Duration) -> bool {
    let started = Instant::now();
    while running(pid) {
        if started.elapsed() > limit {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

#[test]
fn a_leader_whose_parent_dies_ends_its_group_within_an_interval() {
    let mut case = Case::start("leader");
    thread::sleep(EVERY * 5);
    assert!(
        running(case.worker) && running(case.member),
        "the parent lives"
    );
    case.kill_parent();
    let limit = EVERY + Duration::from_secs(1);
    assert!(gone_within(case.worker, limit), "the watched process");
    assert!(gone_within(case.member, limit), "its group");
}

#[test]
fn a_process_in_another_group_ends_only_itself() {
    let mut case = Case::start("member");
    case.kill_parent();
    assert!(gone_within(case.worker, EVERY + Duration::from_secs(1)));
    thread::sleep(EVERY * 3);
    assert!(
        running(case.member),
        "the group it does not lead is left alone"
    );
}
