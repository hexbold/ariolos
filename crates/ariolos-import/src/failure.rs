//! `ImportFailure` and its stable codes, plus the unwinding failure deep code uses where exact
//! arithmetic or the model's bounds would fail.

use std::cell::RefCell;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

/// `ImportFailure.code`. The strings are a stable contract; never rename them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailureCode {
    BadFile,
    TooLarge,
    Empty,
    Internal,
}

impl FailureCode {
    pub fn code(self) -> &'static str {
        match self {
            FailureCode::BadFile => "bad_file",
            FailureCode::TooLarge => "too_large",
            FailureCode::Empty => "empty",
            FailureCode::Internal => "internal",
        }
    }
}

/// The file cannot be imported. `detail` is a fixed message: it never quotes the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFailure {
    pub code: FailureCode,
    pub detail: String,
}

impl ImportFailure {
    pub fn new(code: FailureCode, detail: &str) -> ImportFailure {
        ImportFailure {
            code,
            detail: detail.to_string(),
        }
    }
}

impl fmt::Display for ImportFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.code(), self.detail)
    }
}

impl std::error::Error for ImportFailure {}

/// Fails the whole import from deep inside (exact arithmetic overflow, division by zero, a
/// value beyond the score model's bounds): unwinds with an [`ImportFailure`] payload through
/// `std::panic::resume_unwind`, which prints nothing. [`catch`] turns it back into an error.
pub fn bail(code: FailureCode, detail: &str) -> ! {
    panic::resume_unwind(Box::new(ImportFailure::new(code, detail)))
}

thread_local! {
    /// `file:line` of the last panic on this thread, kept by the quiet hook.
    static LAST_PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn take_last_panic() -> Option<String> {
    LAST_PANIC
        .try_with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.take()))
        .ok()
        .flatten()
}

/// The source file of a panic without machine paths: from the crate directory on
/// (`ariolos-import/src/builder/items.rs`), a relative path as it is, else the file name.
fn short_path(file: &str) -> &str {
    match file.rfind("crates/") {
        Some(i) => &file[i + "crates/".len()..],
        None if !file.starts_with(['/', '\\']) && !file.contains(':') => file,
        None => file.rsplit(['/', '\\']).next().unwrap_or(file),
    }
}

/// Runs `f`, returning a [`bail`] payload as its error and any other panic (a bug) as
/// `internal`, its detail naming the panic location when [`install_quiet_panic_hook`] ran.
pub fn catch<T>(f: impl FnOnce() -> Result<T, ImportFailure>) -> Result<T, ImportFailure> {
    take_last_panic();
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(payload) => match payload.downcast::<ImportFailure>() {
            Ok(failure) => Err(*failure),
            Err(_) => Err(ImportFailure {
                code: FailureCode::Internal,
                detail: match take_last_panic() {
                    Some(at) => format!("the importer failed at {at}"),
                    None => "the importer failed".to_string(),
                },
            }),
        },
    }
}

/// For the CLI: a process-wide panic hook that prints nothing and keeps the location
/// (`file:line`, never a message, which could quote input) of the last panic for [`catch`],
/// so a failure stays one stderr line. Library users keeping the default hook get `internal`
/// without a location.
pub fn install_quiet_panic_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        panic::set_hook(Box::new(|info| {
            let at = info
                .location()
                .map(|l| format!("{}:{}", short_path(&l.file().replace('\\', "/")), l.line()));
            let _ = LAST_PANIC.try_with(|c| {
                if let Ok(mut c) = c.try_borrow_mut() {
                    *c = at;
                }
            });
        }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bail_returns_its_failure_through_catch() {
        let r: Result<(), ImportFailure> = catch(|| bail(FailureCode::TooLarge, "too big"));
        assert_eq!(r, Err(ImportFailure::new(FailureCode::TooLarge, "too big")));
        assert_eq!(catch(|| Ok(3)), Ok(3));
        let e = ImportFailure::new(FailureCode::Empty, "no notes");
        assert_eq!(catch::<()>(|| Err(e.clone())), Err(e));
    }

    #[test]
    fn other_panics_are_internal_and_quote_nothing() {
        // without the quiet hook (tests keep the default one) there is no location
        let r: Result<(), ImportFailure> = catch(|| panic!("secret-input"));
        assert_eq!(
            r,
            Err(ImportFailure::new(
                FailureCode::Internal,
                "the importer failed"
            ))
        );
    }

    #[test]
    fn short_paths_hide_the_machine() {
        assert_eq!(
            short_path("/home/x/repo/crates/ariolos-import/src/read.rs"),
            "ariolos-import/src/read.rs"
        );
        assert_eq!(short_path("/home/x/.cargo/registry/src/a/lib.rs"), "lib.rs");
        assert_eq!(short_path("lib.rs"), "lib.rs");
        assert_eq!(
            short_path("ariolos-import/src/a.rs"),
            "ariolos-import/src/a.rs"
        );
        assert_eq!(short_path("C:\\x\\y.rs"), "y.rs");
    }
}
