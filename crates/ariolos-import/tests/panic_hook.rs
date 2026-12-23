//! The CLI's quiet panic hook, in a process of its own (the hook is process-wide): a panic
//! becomes `internal` with the panic's location and never its message.

use ariolos_import::{catch, install_quiet_panic_hook, FailureCode, ImportFailure};

#[test]
fn a_panic_is_internal_with_its_location_only() {
    install_quiet_panic_hook();
    let r: Result<(), ImportFailure> = catch(|| panic!("secret-input"));
    let failure = r.unwrap_err();
    assert_eq!(failure.code, FailureCode::Internal);
    assert!(!failure.detail.contains("secret"), "{}", failure.detail);
    let at = failure
        .detail
        .strip_prefix("the importer failed at ")
        .unwrap_or_else(|| panic!("{}", failure.detail));
    assert!(at.contains("ariolos-import/tests/panic_hook.rs:"), "{at}");
    assert!(!at.starts_with('/'), "{at}");
    // a later failure that is no panic carries no stale location
    let plain = ImportFailure::new(FailureCode::Empty, "no notes");
    assert_eq!(catch::<()>(|| Err(plain.clone())), Err(plain));
}
