//! The seccomp-bpf deny-list (`SECCOMP_SET_MODE_FILTER`). A deny-list with a hard ceiling, so
//! nothing newer than the reviewed syscall table is open by default: `arch != x86_64` and x32
//! calls are killed, `nr > 450` returns ENOSYS, a fixed set of syscalls returns EPERM/ENOSYS/
//! EOPNOTSUPP, `clone`/`ioctl`/`fcntl`/`personality` are argument-checked, everything else is
//! allowed.
//! `no_new_privs` must be set before [`install_program`]. BPF jump offsets are 8-bit, so each
//! rule emits its own `RET` rather than jumping to a shared one.

use std::io;

// Classic-BPF opcodes (u16 `sock_filter.code`); libc's several typed copies are avoided.
const LD: u16 = 0x00;
const W: u16 = 0x00;
const ABS: u16 = 0x20;
const JMP: u16 = 0x05;
const JEQ: u16 = 0x10;
const JGE: u16 = 0x30;
const JGT: u16 = 0x20;
const RET: u16 = 0x06;
const ALU: u16 = 0x04;
const AND: u16 = 0x50;

const AUDIT_ARCH_X86_64: u32 = 0xC000_003E;
const X32_BIT: u32 = 0x4000_0000;
const TIOCSTI: u32 = 0x5412;
const TIOCLINUX: u32 = 0x541C;
// Inode-attribute requests that need only ownership, which Landlock ABI 4 does not mediate
// (values from the UAPI headers: <linux/fs.h>, <linux/fsverity.h>, <linux/fscrypt.h>).
const FS_IOC_SETFLAGS: u32 = 0x4008_6602;
const FS_IOC32_SETFLAGS: u32 = 0x4004_6602;
const FS_IOC_FSSETXATTR: u32 = 0x401C_5820;
const FS_IOC_SETVERSION: u32 = 0x4008_7602;
const FS_IOC32_SETVERSION: u32 = 0x4004_7602;
const FS_IOC_ENABLE_VERITY: u32 = 0x4080_6685;
const FS_IOC_SET_ENCRYPTION_POLICY: u32 = 0x800C_6613;
/// `F_SETLEASE` needs only ownership; `F_SET_RW_HINT` needs nothing (it sets the inode's hint).
const F_SETLEASE: u32 = 1024;
const F_SET_RW_HINT: u32 = 1036;
/// `__NR_io_pgetevents` (`<asm/unistd_64.h>`); libc's x86_64 table lacks it.
const SYS_IO_PGETEVENTS: libc::c_long = 333;

// `seccomp_data` field offsets.
const OFF_NR: u32 = 0;
const OFF_ARCH: u32 = 4;
const OFF_ARG0: u32 = 16;
const OFF_ARG1: u32 = 24;

/// The highest reviewed x86_64 syscall number (`set_mempolicy_home_node` = 450); anything above
/// it returns ENOSYS, so a kernel/glibc upgrade cannot silently open a new mutator.
pub const CEILING: libc::c_long = libc::SYS_set_mempolicy_home_node;

fn kill() -> u32 {
    libc::SECCOMP_RET_KILL_PROCESS
}
fn errno(e: u32) -> u32 {
    libc::SECCOMP_RET_ERRNO | (e & libc::SECCOMP_RET_DATA)
}

/// The `SECCOMP_RET_ERRNO` action value for `e` (so a test can pin [`deny_table`]).
pub fn errno_value(e: u32) -> u32 {
    errno(e)
}
fn allow() -> u32 {
    libc::SECCOMP_RET_ALLOW
}

fn stmt(code: u16, k: u32) -> libc::sock_filter {
    libc::sock_filter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}
fn jmp(code: u16, k: u32, jt: u8, jf: u8) -> libc::sock_filter {
    libc::sock_filter { code, jt, jf, k }
}

/// Syscalls denied with a flat action, by (`SYS_*`, errno). Exposed so a test pins the table.
pub fn deny_table() -> Vec<(libc::c_long, u32)> {
    let eperm: &[libc::c_long] = &[
        // socket family (the only block on pathname/abstract/netlink unix sockets)
        libc::SYS_socket,
        libc::SYS_socketpair,
        libc::SYS_connect,
        libc::SYS_bind,
        // mount / filesystem API
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_fsopen,
        libc::SYS_fsconfig,
        libc::SYS_fsmount,
        libc::SYS_fspick,
        libc::SYS_open_tree,
        libc::SYS_move_mount,
        libc::SYS_mount_setattr,
        // namespaces
        libc::SYS_unshare,
        libc::SYS_setns,
        // tracing / cross-process
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_kcmp,
        libc::SYS_pidfd_getfd,
        libc::SYS_process_madvise,
        // kernel surface
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        // kernel AIO: one host-wide event pool (`aio-max-nr`), not namespaced
        libc::SYS_io_setup,
        libc::SYS_io_destroy,
        libc::SYS_io_submit,
        libc::SYS_io_cancel,
        libc::SYS_io_getevents,
        SYS_IO_PGETEVENTS,
        libc::SYS_userfaultfd,
        libc::SYS_memfd_secret,
        libc::SYS_name_to_handle_at,
        libc::SYS_open_by_handle_at,
        libc::SYS_acct,
        libc::SYS_swapon,
        libc::SYS_swapoff,
        libc::SYS_reboot,
        libc::SYS_syslog,
        libc::SYS_sysfs,
        libc::SYS_uselib,
        libc::SYS_ustat,
        libc::SYS_vhangup,
        libc::SYS_iopl,
        libc::SYS_ioperm,
        libc::SYS_modify_ldt,
        libc::SYS_quotactl,
        libc::SYS_quotactl_fd,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_kexec_load,
        libc::SYS_kexec_file_load,
        libc::SYS_lookup_dcookie,
        libc::SYS_mbind,
        libc::SYS_set_mempolicy,
        libc::SYS_set_mempolicy_home_node,
        libc::SYS_migrate_pages,
        libc::SYS_move_pages,
        // any process may set best-effort I/O priority
        libc::SYS_ioprio_set,
        libc::SYS_clock_settime,
        libc::SYS_clock_adjtime,
        libc::SYS_settimeofday,
        libc::SYS_adjtimex,
        // metadata mutation Landlock does not mediate
        libc::SYS_chmod,
        libc::SYS_fchmod,
        libc::SYS_fchmodat,
        libc::SYS_chown,
        libc::SYS_fchown,
        libc::SYS_fchownat,
        libc::SYS_lchown,
        libc::SYS_setxattr,
        libc::SYS_lsetxattr,
        libc::SYS_fsetxattr,
        libc::SYS_removexattr,
        libc::SYS_lremovexattr,
        libc::SYS_fremovexattr,
        libc::SYS_utime,
        libc::SYS_utimes,
        libc::SYS_futimesat,
        libc::SYS_utimensat,
        // xattr reads
        libc::SYS_getxattr,
        libc::SYS_lgetxattr,
        libc::SYS_listxattr,
        libc::SYS_llistxattr,
        // inotify (watches count per user up the userns chain)
        libc::SYS_inotify_init,
        libc::SYS_inotify_init1,
        libc::SYS_fanotify_init,
        // exec surface
        libc::SYS_execveat,
        libc::SYS_memfd_create,
    ];
    let mut table: Vec<(libc::c_long, u32)> = eperm
        .iter()
        .map(|&nr| (nr, errno(libc::EPERM as u32)))
        .collect();
    // glibc retries `clone` after ENOSYS on `clone3`.
    table.push((libc::SYS_clone3, errno(libc::ENOSYS as u32)));
    // `posix_fallocate` then falls back to plain writes, which RLIMIT_FSIZE bounds.
    table.push((libc::SYS_fallocate, errno(libc::EOPNOTSUPP as u32)));
    table
}

/// Requests denied with EPERM by the low 32 bits of arg1 (the `ioctl` request, the `fcntl`
/// command), per syscall; the high word is never required to be zero. Exposed so a test pins it.
pub fn arg1_deny_table() -> Vec<(libc::c_long, Vec<u32>)> {
    vec![
        (
            libc::SYS_ioctl,
            vec![
                TIOCSTI,
                TIOCLINUX,
                FS_IOC_SETFLAGS,
                FS_IOC32_SETFLAGS,
                FS_IOC_FSSETXATTR,
                FS_IOC_SETVERSION,
                FS_IOC32_SETVERSION,
                FS_IOC_ENABLE_VERITY,
                FS_IOC_SET_ENCRYPTION_POLICY,
            ],
        ),
        (libc::SYS_fcntl, vec![F_SETLEASE, F_SET_RW_HINT]),
    ]
}

/// The classic-BPF program: the arch/x32/ceiling gate, the flat deny table, the argument-checked
/// `clone`/`ioctl`/`fcntl`/`personality` rules, then `ALLOW`.
#[allow(clippy::vec_init_then_push)] // the instruction-by-instruction build reads as assembly
pub fn program() -> Vec<libc::sock_filter> {
    let mut p = Vec::new();
    // arch gate: non-x86_64 is killed.
    p.push(stmt(LD | W | ABS, OFF_ARCH));
    p.push(jmp(JMP | JEQ, AUDIT_ARCH_X86_64, 1, 0));
    p.push(stmt(RET, kill()));
    // nr gate: x32 killed, anything past the reviewed table → ENOSYS.
    p.push(stmt(LD | W | ABS, OFF_NR));
    p.push(jmp(JMP | JGE, X32_BIT, 0, 1));
    p.push(stmt(RET, kill()));
    p.push(jmp(JMP | JGT, CEILING as u32, 0, 1));
    p.push(stmt(RET, errno(libc::ENOSYS as u32)));
    // Flat denies; A still holds nr.
    for (nr, action) in deny_table() {
        p.push(jmp(JMP | JEQ, nr as u32, 0, 1));
        p.push(stmt(RET, action));
    }
    // clone: any CLONE_NEW* bit → EPERM, else allow. Block restores A = nr.
    let new_mask = (libc::CLONE_NEWNS
        | libc::CLONE_NEWCGROUP
        | libc::CLONE_NEWUTS
        | libc::CLONE_NEWIPC
        | libc::CLONE_NEWUSER
        | libc::CLONE_NEWPID
        | libc::CLONE_NEWNET) as u32;
    p.push(jmp(JMP | JEQ, libc::SYS_clone as u32, 0, 5));
    p.push(stmt(LD | W | ABS, OFF_ARG0));
    p.push(stmt(ALU | AND, new_mask));
    p.push(jmp(JMP | JEQ, 0, 1, 0));
    p.push(stmt(RET, errno(libc::EPERM as u32)));
    p.push(stmt(LD | W | ABS, OFF_NR));
    // ioctl/fcntl: arg1 low word in the table → EPERM, else the next rule. Another nr skips the
    // load, two instructions per value and the reload. Each block restores A = nr.
    for (nr, values) in arg1_deny_table() {
        let skip = u8::try_from(2 * values.len() + 2).expect("BPF jump offset");
        p.push(jmp(JMP | JEQ, nr as u32, 0, skip));
        p.push(stmt(LD | W | ABS, OFF_ARG1));
        for value in values {
            p.push(jmp(JMP | JEQ, value, 0, 1));
            p.push(stmt(RET, errno(libc::EPERM as u32)));
        }
        p.push(stmt(LD | W | ABS, OFF_NR));
    }
    // personality: EPERM unless arg0 is 0 or 0xFFFFFFFF (the query).
    p.push(jmp(JMP | JEQ, libc::SYS_personality as u32, 0, 5));
    p.push(stmt(LD | W | ABS, OFF_ARG0));
    p.push(jmp(JMP | JEQ, 0, 2, 0));
    p.push(jmp(JMP | JEQ, 0xFFFF_FFFF, 1, 0));
    p.push(stmt(RET, errno(libc::EPERM as u32)));
    p.push(stmt(LD | W | ABS, OFF_NR));
    // Default.
    p.push(stmt(RET, allow()));
    p
}

/// Installs a prebuilt filter with `seccomp(SECCOMP_SET_MODE_FILTER)` (no allocation, for the
/// post-fork path). `no_new_privs` must be set.
pub fn install_program(filter: &[libc::sock_filter]) -> io::Result<()> {
    let prog = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_ptr() as *mut libc::sock_filter,
    };
    // SAFETY: `prog` points at `filter`, valid for the call; no flags.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_seccomp,
            libc::SECCOMP_SET_MODE_FILTER,
            0,
            &prog as *const libc::sock_fprog,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
