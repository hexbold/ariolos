//! Types the Ariolos commands share: the score display setting and the error codes.

pub mod display;
mod json;

/// A failure a command reports before it does any work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// The arguments are not a form the command accepts.
    InvalidArguments,
}

impl ErrorCode {
    /// The process exit code of the failure.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::InvalidArguments => 2,
        }
    }

    /// The line a command prints on stderr.
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidArguments => "Invalid command arguments.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_arguments_exit_2_with_one_line() {
        let code = ErrorCode::InvalidArguments;
        assert_eq!(code.exit_code(), 2);
        assert_eq!(code.message(), "Invalid command arguments.");
        assert!(!code.message().contains('\n'));
    }
}
