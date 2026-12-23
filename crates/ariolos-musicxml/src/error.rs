use std::fmt;

/// An export failure: a stable `code` to branch on and a fixed message that never contains
/// source text or model values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportError {
    code: &'static str,
    message: &'static str,
}

pub type R<T> = Result<T, ExportError>;

impl ExportError {
    /// The request envelope is not valid JSON or has unknown, missing or duplicate fields.
    pub fn request(message: &'static str) -> ExportError {
        ExportError {
            code: "invalid_request",
            message,
        }
    }

    /// The model is not a valid score model.
    pub fn model(message: &'static str) -> ExportError {
        ExportError {
            code: "invalid_model",
            message,
        }
    }

    /// The model is valid but uses something this exporter cannot write.
    pub fn unsupported(message: &'static str) -> ExportError {
        ExportError {
            code: "unsupported_score",
            message,
        }
    }

    /// A size, depth or arithmetic bound was exceeded.
    pub fn limit(message: &'static str) -> ExportError {
        ExportError {
            code: "export_limit",
            message,
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &'static str {
        self.message
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ExportError {}
