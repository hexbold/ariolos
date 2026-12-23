//! What a score worker needs from the system (POSIX only): resource limits, process groups and
//! the watch of its parent.

#![cfg(unix)]

mod group;
pub mod limits;
pub mod parent;
