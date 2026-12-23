//! Tighten-only resource limits.

use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Cpu,
    FileSize,
    Core,
    OpenFiles,
}

/// The (soft, hard) pair to set when `old` is the current pair (`None` = infinity): never
/// above the current values.
pub fn tightened(old: (Option<u64>, Option<u64>), soft: u64, hard: u64) -> (u64, u64) {
    let hard = old.1.map_or(hard, |old_hard| hard.min(old_hard));
    let soft = old.0.map_or(soft, |old_soft| soft.min(old_soft));
    (soft.min(hard), hard)
}

/// The current (soft, hard) pair of `resource` on this process (`None` = infinity).
pub fn current(resource: Resource) -> io::Result<(Option<u64>, Option<u64>)> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes one rlimit into the valid, exclusively borrowed `limit`.
    if unsafe { libc::getrlimit(kind(resource), &mut limit) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let finite = |value: libc::rlim_t| (value != libc::RLIM_INFINITY).then_some(value);
    Ok((finite(limit.rlim_cur), finite(limit.rlim_max)))
}

/// Sets [`tightened`] limits on this process (children inherit them).
pub fn tighten(resource: Resource, soft: u64, hard: u64) -> io::Result<()> {
    let (soft, hard) = tightened(current(resource)?, soft, hard);
    let limit = libc::rlimit {
        rlim_cur: soft as libc::rlim_t,
        rlim_max: hard as libc::rlim_t,
    };
    // SAFETY: setrlimit only reads the valid `limit`.
    if unsafe { libc::setrlimit(kind(resource), &limit) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
type Kind = libc::__rlimit_resource_t;
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
type Kind = libc::c_int;

fn kind(resource: Resource) -> Kind {
    match resource {
        Resource::Cpu => libc::RLIMIT_CPU,
        Resource::FileSize => libc::RLIMIT_FSIZE,
        Resource::Core => libc::RLIMIT_CORE,
        Resource::OpenFiles => libc::RLIMIT_NOFILE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_relaxes_inherited_bounds() {
        assert_eq!(tightened((Some(8), Some(12)), 25, 30), (8, 12));
    }

    #[test]
    fn infinite_bounds_take_the_wanted_values() {
        assert_eq!(tightened((None, None), 25, 30), (25, 30));
        assert_eq!(tightened((None, Some(20)), 25, 30), (20, 20));
        assert_eq!(tightened((Some(40), None), 25, 30), (25, 30));
        assert_eq!(tightened((None, None), 0, 0), (0, 0));
    }
}
