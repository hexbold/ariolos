//! The confinement an `ariolos score` worker applies to itself. The argv stays the caller's, so
//! command wrappers still log and exec it; the caller asks with [`MARKER`], whose value is a
//! [`WorkerSpec`], and makes the worker's private tmp its cwd. [`enter`] runs first in every
//! `score` command, before stdin is read: a marked worker confines itself or exits with
//! [`FAILED`] and one stderr line. An unmarked one only starts the parent watch. [`available`]
//! and [`check`] probe the Linux x86_64 requirements. On macOS workers apply resource limits
//! only.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use super::{quote, Unavailable, BAD_PATH};

/// The variable a caller sets on a worker it wants confined.
pub const MARKER: &str = "ARIOLOS_WORKER_CONFINE";
/// Resource budgets only. This marker never claims filesystem or network isolation.
#[cfg(target_os = "macos")]
pub const LIMITS_MARKER: &str = "ARIOLOS_WORKER_LIMITS";
/// A marked worker's exit code when it could not apply the requested policy.
pub const FAILED: u8 = 70;
/// [`WorkerSpec::encode`]'s field separator: [`quote`] refuses it in a path.
const SEPARATOR: u8 = b'\t';

/// One confined run’s bounds and grants. Only Linux grants access to the private cwd.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerSpec {
    /// Linux `RLIMIT_AS`, soft and hard. On macOS the parent monitors RSS.
    pub address_bytes: u64,
    /// `RLIMIT_CPU`'s soft limit; the hard one is a second later.
    pub cpu_seconds: u64,
    /// Single files the worker may read (the importer's `--check-midi` file).
    pub reads: Vec<PathBuf>,
}

impl WorkerSpec {
    /// `as=<bytes>\tcpu=<seconds>[\tread=<path>]…`; a read is absolute and passes [`quote`].
    pub fn encode(&self) -> Result<OsString, Unavailable> {
        let mut value = format!("as={}\tcpu={}", self.address_bytes, self.cpu_seconds).into_bytes();
        for path in &self.reads {
            quote(path.as_os_str())?;
            if !path.is_absolute() {
                return Err(BAD_PATH);
            }
            value.push(SEPARATOR);
            value.extend_from_slice(b"read=");
            value.extend_from_slice(path.as_os_str().as_bytes());
        }
        Ok(OsString::from_vec(value))
    }

    /// The exact inverse of [`WorkerSpec::encode`]; anything else is `None`.
    pub fn decode(value: &OsStr) -> Option<Self> {
        let mut fields = value.as_bytes().split(|&byte| byte == SEPARATOR);
        let number = |field: Option<&[u8]>, key: &[u8]| -> Option<u64> {
            let digits = field?.strip_prefix(key)?;
            let text = std::str::from_utf8(digits).ok()?;
            let plain = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
            plain.then(|| text.parse().ok()).flatten()
        };
        let address_bytes = number(fields.next(), b"as=")?;
        let cpu_seconds = number(fields.next(), b"cpu=")?;
        let mut reads = Vec::new();
        for field in fields {
            let path = PathBuf::from(OsStr::from_bytes(field.strip_prefix(b"read=")?));
            if !path.is_absolute() || quote(path.as_os_str()).is_err() {
                return None;
            }
            reads.push(path);
        }
        Some(WorkerSpec {
            address_bytes,
            cpu_seconds,
            reads,
        })
    }
}

/// Apply limits before processing any score input and keep the parent watchdog.
#[cfg(target_os = "macos")]
fn apply_limits(value: &OsStr) -> std::io::Result<()> {
    use ariolos_process::limits::{self, Resource};
    use std::os::unix::fs::MetadataExt;
    let spec = WorkerSpec::decode(value).ok_or(std::io::ErrorKind::InvalidInput)?;
    let cwd = std::fs::metadata(".")?;
    // SAFETY: geteuid has no preconditions or failure mode.
    let own = cwd.uid() == unsafe { libc::geteuid() };
    if !own || cwd.mode() & 0o077 != 0 || !spec.reads.is_empty() || spec.cpu_seconds == 0 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    limits::tighten(Resource::Core, 0, 0)?;
    limits::tighten(
        Resource::Cpu,
        spec.cpu_seconds,
        spec.cpu_seconds.saturating_add(1),
    )
}

/// The first step of every `score` command. A request for full confinement must
/// never silently become a resource-only run, even on an unsupported platform.
pub fn enter() {
    let Some(value) = std::env::var_os(MARKER) else {
        #[cfg(target_os = "macos")]
        if let Some(budget) = std::env::var_os(LIMITS_MARKER) {
            if apply_limits(&budget).is_err() {
                eprintln!("score worker: resource limits unavailable");
                std::process::exit(i32::from(FAILED));
            }
        }
        ariolos_process::parent::watch_if_marked();
        return;
    };
    if confine(&value).is_err() {
        let line = b"worker sandbox: the worker could not be confined\n";
        // SAFETY: one write of a static buffer to stderr (a closed pipe must not panic here).
        unsafe { libc::write(2, line.as_ptr().cast(), line.len()) };
        std::process::exit(i32::from(FAILED));
    }
}

/// The first layer a host lacks when a worker cannot confine itself there ([`check`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Not Linux x86_64: the sandbox and its seccomp tables build only there.
    Architecture,
    /// No unprivileged user namespace with its network, IPC and PID namespaces: turned off, or
    /// restricted by AppArmor (as stock Ubuntu 24.04 may).
    UserNamespaces,
    /// Landlock is off or older than ABI 4.
    Landlock,
    /// The seccomp filter could not be installed.
    Seccomp,
    /// Another step, no kernel layer: the private tmp, a resource limit, the OOM preference,
    /// PDEATHSIG, `no_new_privs` or the fork into the worker.
    Setup,
}

/// The probe: whether a worker can confine itself here, with `tmp` (a private folder
/// the caller owns) as its cwd. Forks; the caller may be multi-threaded.
pub fn available(tmp: &Path) -> bool {
    check(tmp).is_ok()
}

/// [`available`] with its reason: the first layer that failed in the probe.
pub fn check(tmp: &Path) -> Result<(), Missing> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        super::linux::worker::probe(tmp)
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        let _ = tmp;
        Err(Missing::Architecture)
    }
}

/// Confines this (single-threaded) process with its cwd as the tmp; returns in the worker.
fn confine(value: &OsStr) -> std::io::Result<()> {
    let spec = WorkerSpec::decode(value)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let binary = std::env::current_exe()?;
        let prepared = super::linux::worker::prepare(&spec, Path::new("."), Some(&binary))?;
        super::linux::worker::apply(&prepared)
    }
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        let _ = spec;
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(reads: &[&str]) -> WorkerSpec {
        WorkerSpec {
            address_bytes: 1 << 30,
            cpu_seconds: 120,
            reads: reads.iter().map(PathBuf::from).collect(),
        }
    }

    #[test]
    fn a_spec_round_trips_and_names_its_fields() {
        let plain = spec(&[]);
        assert_eq!(plain.encode().unwrap(), "as=1073741824\tcpu=120");
        let read = spec(&["/s/tmpabcdefgh/score.midi", "/ü ber/x"]);
        let value = read.encode().unwrap();
        assert_eq!(
            value,
            "as=1073741824\tcpu=120\tread=/s/tmpabcdefgh/score.midi\tread=/ü ber/x"
        );
        for spec in [plain, read] {
            assert_eq!(WorkerSpec::decode(&spec.encode().unwrap()), Some(spec));
        }
    }

    #[test]
    fn a_relative_or_control_character_read_is_refused() {
        for bad in ["relative/x", "/a\nb", "/a\tb"] {
            assert_eq!(spec(&[bad]).encode(), Err(BAD_PATH), "{bad:?}");
        }
        let non_utf8 = PathBuf::from(OsStr::from_bytes(b"/a\xffb"));
        let spec = WorkerSpec {
            reads: vec![non_utf8],
            ..spec(&[])
        };
        assert_eq!(spec.encode(), Err(BAD_PATH));
    }

    #[test]
    fn decode_accepts_nothing_but_the_encoding() {
        for bad in [
            "",
            "as=1",
            "cpu=1\tas=1",
            "as=1\tcpu=",
            "as=+1\tcpu=1",
            "as=1\tcpu=1x",
            "as=1\tcpu=1\t",
            "as=1\tcpu=1\tread=relative",
            "as=1\tcpu=1\tread=/a\nb",
            "as=1\tcpu=1\tother=/a",
            "as=99999999999999999999\tcpu=1",
        ] {
            assert_eq!(WorkerSpec::decode(OsStr::new(bad)), None, "{bad:?}");
        }
    }
}
