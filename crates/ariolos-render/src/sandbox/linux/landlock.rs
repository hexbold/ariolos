//! Landlock ABI 4 (`landlock_create_ruleset`/`add_rule`/`restrict_self`) raw syscalls and the
//! access-right constants, which `libc` 0.2.186 does not export. Filesystem rights are the 15
//! ABI-4 bits (EXECUTE … TRUNCATE; IOCTL_DEV is ABI 5 and never handled); net rights are the
//! two TCP bits. Values from the kernel UAPI (`linux/landlock.h`).

use std::io;
use std::os::unix::io::RawFd;

// Filesystem access rights (ABI 1–4).
pub const FS_EXECUTE: u64 = 1 << 0;
pub const FS_WRITE_FILE: u64 = 1 << 1;
pub const FS_READ_FILE: u64 = 1 << 2;
pub const FS_READ_DIR: u64 = 1 << 3;
pub const FS_REMOVE_DIR: u64 = 1 << 4;
pub const FS_REMOVE_FILE: u64 = 1 << 5;
pub const FS_MAKE_CHAR: u64 = 1 << 6;
pub const FS_MAKE_DIR: u64 = 1 << 7;
pub const FS_MAKE_REG: u64 = 1 << 8;
pub const FS_MAKE_SOCK: u64 = 1 << 9;
pub const FS_MAKE_FIFO: u64 = 1 << 10;
pub const FS_MAKE_BLOCK: u64 = 1 << 11;
pub const FS_MAKE_SYM: u64 = 1 << 12;
pub const FS_REFER: u64 = 1 << 13;
pub const FS_TRUNCATE: u64 = 1 << 14;

/// Every ABI-4 filesystem right: the handled set, so a right no rule grants is denied.
pub const FS_ALL: u64 = FS_EXECUTE
    | FS_WRITE_FILE
    | FS_READ_FILE
    | FS_READ_DIR
    | FS_REMOVE_DIR
    | FS_REMOVE_FILE
    | FS_MAKE_CHAR
    | FS_MAKE_DIR
    | FS_MAKE_REG
    | FS_MAKE_SOCK
    | FS_MAKE_FIFO
    | FS_MAKE_BLOCK
    | FS_MAKE_SYM
    | FS_REFER
    | FS_TRUNCATE;

// Network access rights (ABI 4).
pub const NET_BIND_TCP: u64 = 1 << 0;
pub const NET_CONNECT_TCP: u64 = 1 << 1;
pub const NET_ALL: u64 = NET_BIND_TCP | NET_CONNECT_TCP;

/// Read-only on a data tree: read files and list directories.
pub const RO_TREE: u64 = FS_READ_FILE | FS_READ_DIR;
/// The job directory: read/write file, read dir, truncate, make-reg, make-dir,
/// remove-file, remove-dir, refer. No make-sym/sock/fifo, so a planted symlink is denied.
pub const RW_JOB: u64 = FS_READ_FILE
    | FS_WRITE_FILE
    | FS_READ_DIR
    | FS_REMOVE_DIR
    | FS_REMOVE_FILE
    | FS_MAKE_DIR
    | FS_MAKE_REG
    | FS_TRUNCATE
    | FS_REFER;

const RULE_PATH_BENEATH: u32 = 1;

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
    handled_access_net: u64,
}

#[repr(C, packed)]
struct PathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

/// `landlock_create_ruleset(NULL, 0, LANDLOCK_CREATE_RULESET_VERSION)` → the ABI version.
pub fn abi_version() -> io::Result<i32> {
    const VERSION: u32 = 1 << 0;
    // SAFETY: a NULL attr with size 0 and the version flag only queries the ABI.
    let rc = unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, 0usize, 0usize, VERSION) };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(rc as i32)
}

/// A ruleset handling every ABI-4 FS right and both TCP rights.
pub fn create_ruleset() -> io::Result<RawFd> {
    let attr = RulesetAttr {
        handled_access_fs: FS_ALL,
        handled_access_net: NET_ALL,
    };
    let size = std::mem::size_of::<RulesetAttr>();
    // SAFETY: `attr` is a valid, fully initialised struct of `size` bytes; flags 0.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const RulesetAttr,
            size,
            0u32,
        )
    };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(rc as RawFd)
}

/// Adds a `path_beneath` rule granting `access` under the directory/file `parent_fd` (an
/// `O_PATH` fd the caller keeps open for the call).
pub fn add_path_rule(ruleset: RawFd, parent_fd: RawFd, access: u64) -> io::Result<()> {
    let attr = PathBeneathAttr {
        allowed_access: access,
        parent_fd,
    };
    // SAFETY: `attr` is valid for the call; the rule type matches the struct.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_landlock_add_rule,
            ruleset,
            RULE_PATH_BENEATH,
            &attr as *const PathBeneathAttr,
            0u32,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// `landlock_restrict_self(ruleset, 0)`: enforces the ruleset on this process and its
/// descendants. The caller must already have set `no_new_privs` (this does not).
pub fn restrict_self(ruleset: RawFd) -> io::Result<()> {
    // SAFETY: a plain restrict call with flags 0 on an owned ruleset fd.
    let rc = unsafe { libc::syscall(libc::SYS_landlock_restrict_self, ruleset, 0u32) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
