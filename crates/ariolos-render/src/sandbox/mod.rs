//! The confinement a score worker applies to itself ([`worker`]). On Linux x86_64 the layers
//! are a namespace set, resource limits, Landlock and seccomp (`linux`); on macOS a worker
//! applies resource limits only.

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub mod linux;
pub mod worker;

use std::ffi::OsStr;

const BAD_PATH: Unavailable = Unavailable("This path is not supported.");

/// A refusal with its message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable(pub &'static str);

/// A path as a quoted string literal: `"` and `\` escaped, non-ASCII kept; control characters
/// and non-UTF-8 paths are refused.
pub fn quote(value: &OsStr) -> Result<String, Unavailable> {
    let text = value.to_str().ok_or(BAD_PATH)?;
    if text.chars().any(|c| u32::from(c) < 32) {
        return Err(BAD_PATH);
    }
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        if c == '"' || c == '\\' {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    Ok(quoted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    #[test]
    fn quote_escapes_its_delimiters_and_refuses_control_characters() {
        assert_eq!(
            quote(OsStr::new(r#"/a/" (allow default)"#)).unwrap(),
            r#""/a/\" (allow default)""#
        );
        assert_eq!(quote(OsStr::new(r"/a\b")).unwrap(), r#""/a\\b""#);
        assert_eq!(
            quote(OsStr::new("/é/\u{7f}/\u{2028}")).unwrap(),
            "\"/é/\u{7f}/\u{2028}\""
        );
        for bad in ["/a/newline\npath", "/a/\u{1f}", "/a/\t"] {
            assert!(quote(OsStr::new(bad)).is_err(), "{bad:?}");
        }
        assert!(quote(OsStr::from_bytes(b"/a/\xff")).is_err());
    }
}
