//! The seccomp deny tables, pinned entry by entry.

use super::seccomp;

/// The full flat deny table, pinned: removing, adding or re-ruling any entry fails here.
#[test]
fn deny_table_is_pinned_entry_by_entry() {
    let eperm = seccomp::errno_value(libc::EPERM as u32);
    let mut expected: Vec<(libc::c_long, u32)> = [
        libc::SYS_socket,
        libc::SYS_socketpair,
        libc::SYS_connect,
        libc::SYS_bind,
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
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_kcmp,
        libc::SYS_pidfd_getfd,
        libc::SYS_process_madvise,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        libc::SYS_io_setup,
        libc::SYS_io_destroy,
        libc::SYS_io_submit,
        libc::SYS_io_cancel,
        libc::SYS_io_getevents,
        333, // io_pgetevents (not in libc's x86_64 table)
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
        libc::SYS_ioprio_set,
        libc::SYS_clock_settime,
        libc::SYS_clock_adjtime,
        libc::SYS_settimeofday,
        libc::SYS_adjtimex,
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
        libc::SYS_getxattr,
        libc::SYS_lgetxattr,
        libc::SYS_listxattr,
        libc::SYS_llistxattr,
        libc::SYS_inotify_init,
        libc::SYS_inotify_init1,
        libc::SYS_fanotify_init,
        libc::SYS_execveat,
        libc::SYS_memfd_create,
    ]
    .iter()
    .map(|&nr| (nr, eperm))
    .collect();
    expected.push((libc::SYS_clone3, seccomp::errno_value(libc::ENOSYS as u32)));
    expected.push((
        libc::SYS_fallocate,
        seccomp::errno_value(libc::EOPNOTSUPP as u32),
    ));
    assert_eq!(seccomp::deny_table(), expected);
}

/// The argument-checked requests, pinned with their UAPI values (the low word of arg1 → EPERM).
#[test]
fn arg1_deny_table_is_pinned_entry_by_entry() {
    let ioctl = vec![
        0x5412,      // TIOCSTI
        0x541C,      // TIOCLINUX
        0x4008_6602, // FS_IOC_SETFLAGS
        0x4004_6602, // FS_IOC32_SETFLAGS
        0x401C_5820, // FS_IOC_FSSETXATTR
        0x4008_7602, // FS_IOC_SETVERSION
        0x4004_7602, // FS_IOC32_SETVERSION
        0x4080_6685, // FS_IOC_ENABLE_VERITY
        0x800C_6613, // FS_IOC_SET_ENCRYPTION_POLICY
    ];
    let fcntl = vec![1024, 1036]; // F_SETLEASE, F_SET_RW_HINT
    assert_eq!(
        seccomp::arg1_deny_table(),
        [(libc::SYS_ioctl, ioctl), (libc::SYS_fcntl, fcntl)]
    );
}
