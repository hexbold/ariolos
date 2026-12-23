//! Emit: the rewritten model to text.
//!
//! A changed model is printed with `print_score`, parsed with the editor's `parse_detailed` and
//! printed again; the two texts must be equal, so what the editor reads back is exactly what was
//! checked. An unchanged model returns the input itself: printing would only reformat it.

use ariolos_import::{FailureCode, ImportFailure};
use ariolos_score::parser::{Parsed, MAX_SOURCE_BYTES};
use ariolos_score::{parse_detailed, print_score};

use crate::ir::Doc;
use crate::report::Issue;
use crate::LyError;

/// The result text and the editor's parse of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emitted {
    pub text: String,
    pub parsed: Parsed,
}

/// `doc` as text. `unchanged`: no stage changed the model, so the text is `doc.source`.
///
/// Refusals (bugs of a transform when they happen): `self_check.print` (the model cannot be
/// printed), `unsupported:<category>` (the text does not parse; for the input itself this is
/// a file the editor's parser refuses although `parse_export` read it), `self_check.fixpoint`
/// (print, parse, print differs). A printed text over the parser's limit is `too_large`.
pub fn emit(doc: &Doc<'_>, unchanged: bool) -> Result<Emitted, LyError> {
    let unsupported =
        |u: ariolos_score::Unsupported| Issue::new(&format!("unsupported:{}", u.category().code()));
    if unchanged {
        let parsed = parse_detailed(doc.source).map_err(unsupported)?;
        return Ok(Emitted {
            text: doc.source.to_string(),
            parsed,
        });
    }
    let text = print_score(&doc.score).map_err(|_| Issue::new("self_check.print"))?;
    if text.len() > MAX_SOURCE_BYTES {
        return Err(
            ImportFailure::new(FailureCode::TooLarge, "the converted score is too large").into(),
        );
    }
    let parsed = parse_detailed(&text).map_err(unsupported)?;
    let again = print_score(&parsed.score).map_err(|_| Issue::new("self_check.print"))?;
    if again != text {
        return Err(Issue::new("self_check.fixpoint").into());
    }
    Ok(Emitted { text, parsed })
}
