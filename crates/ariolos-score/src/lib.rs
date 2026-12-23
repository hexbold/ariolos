//! The Ariolos score model: serde types for the model JSON (format `ariolos-score` version 1),
//! the parser that reads LilyPond into a model and the printer that turns a model into barwise
//! LilyPond. Model JSON round-trips through [`Score`] unchanged.

use std::fmt;

pub mod frac;
mod json_number;
pub mod model;
pub mod notenames;
pub mod parser;
pub mod printer;
pub mod vocab;
pub mod voicing;

pub use model::Score;
pub use notenames::NoteNames;
pub use parser::{
    parse, parse_detailed, parse_export, Category, ExportParsed, TextBarMusic, Unsupported,
};
pub use printer::{print_measure, print_score};

/// Largest accepted model JSON text.
pub const MAX_MODEL_BYTES: usize = 64 * 1024 * 1024;

/// Largest accepted number of dots on a duration.
pub const MAX_DOTS: u8 = 32;

/// A model that does not conform to the schema (stable `code`, human `message`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelError {
    code: &'static str,
    message: String,
}

impl ModelError {
    pub(crate) fn new(code: &'static str, message: &str) -> ModelError {
        ModelError {
            code,
            message: message.to_string(),
        }
    }

    pub(crate) fn from_serde(e: serde_json::Error) -> ModelError {
        ModelError {
            code: "invalid_model",
            message: e.to_string(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ModelError {}

/// A model the printer cannot print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintError {
    /// A measure with no bar in any listed stream.
    EmptyMeasure,
    /// A note or chord note with neither pitch nor drum.
    MissingPitch,
    /// A tempo with a unit but no bpm.
    MissingBpm,
    /// A context, repeat, lyrics or mode item that needs several lines inside a bar.
    NotOneLine,
    /// Note lengths too large for exact arithmetic.
    Overflow,
}

impl PrintError {
    pub fn code(self) -> &'static str {
        match self {
            PrintError::EmptyMeasure => "print_empty_measure",
            PrintError::MissingPitch => "print_missing_pitch",
            PrintError::MissingBpm => "print_missing_bpm",
            PrintError::NotOneLine => "print_not_one_line",
            PrintError::Overflow => "print_overflow",
        }
    }
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            PrintError::EmptyMeasure => "measure has no bar in the listed streams",
            PrintError::MissingPitch => "note has neither pitch nor drum",
            PrintError::MissingBpm => "tempo has a unit but no bpm",
            PrintError::NotOneLine => "item does not fit on one line",
            PrintError::Overflow => "note lengths overflow exact arithmetic",
        };
        write!(f, "{}: {text}", self.code())
    }
}

impl std::error::Error for PrintError {}
