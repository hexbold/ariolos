//! The Linux x86_64 layers a score worker applies to itself (`worker`): resource limits and
//! the capability drop (`confine`), the OOM preference (`priority`), Landlock (`landlock`) and
//! the seccomp deny-list (`seccomp`). This module only compiles under
//! `cfg(all(target_os = "linux", target_arch = "x86_64"))`.

#[doc(hidden)]
pub mod confine;
#[doc(hidden)]
pub mod landlock;
mod priority;
mod process;
#[doc(hidden)]
pub mod seccomp;
#[cfg(test)]
mod tests;
#[doc(hidden)]
pub mod worker;
