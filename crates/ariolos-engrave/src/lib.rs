//! Music engraver for strict Ariolos notation. See README.md for the design.
//!
//! Pipeline: [`front`] (score model to [`ir::Piece`]) -> [`notation`] -> [`layout`] ->
//! [`scene`] -> [`svg`], [`pdf`], [`dump`]; [`checks`] tests invariants of a scene. [`text`] measures
//! and draws text in the text font for all of them.
//! [`engrave`] runs the whole chain. [`source`] finds where each engraved object is written;
//! [`app`] is the score view (SVG pages, click targets, measure boxes; `ariolos score
//! engrave`).

#![forbid(unsafe_code)]

pub mod app;
pub mod checks;
pub mod combine;
mod cores;
pub mod dump;
pub mod font;
pub mod front;
pub mod ir;
pub mod layout;
pub mod notation;
pub mod pdf;
pub mod scene;
pub mod smufl;
pub mod source;
pub mod svg;
pub mod text;

// The closed lists and readers of the front and the marks, for the strict gate to check its own
// lists against (README, "Closed lists").
pub use front::{clef_names, drum_bar_readable, drum_names, key_fifths, layout_names, mode_names};
pub use layout::marks::{dynamic_names, script_names};

use std::fmt;

/// A refusal or failure with a stable code (`front.repeat`, `font.metadata`, ...), a message
/// that says what to change, and the place (`stream.label`, or a context name) when known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub code: &'static str,
    pub message: String,
    pub at: Option<String>,
}

impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Error {
        Error { code, message: message.into(), at: None }
    }

    pub fn at(mut self, place: impl Into<String>) -> Error {
        self.at = Some(place.into());
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.at {
            Some(at) => write!(f, "{}: {} ({})", at, self.message, self.code),
            None => write!(f, "{} ({})", self.message, self.code),
        }
    }
}

impl std::error::Error for Error {}

/// The names of a `(name, value)` table in order, so an exported list cannot drift from its lookup.
pub(crate) const fn table_names<T, const N: usize>(table: &[(&'static str, T)]) -> [&'static str; N] {
    assert!(N == table.len());
    let mut out = [""; N];
    let mut i = 0;
    while i < N {
        out[i] = table[i].0;
        i += 1;
    }
    out
}

/// Revision of the engraved output: bump it whenever the same source and options engrave to
/// different pages, SVG, anchors or measure boxes (layout, drawing or reply changes), so caches
/// keyed by [`app::engraver_version`] are rebuilt. Also bump it when a reply gains a warning
/// or when the parts output changes (once it exists).
pub const LAYOUT_REVISION: u32 = 23;

/// The music font [`engrave`] and the command line use: Emmentaler, LilyPond's font, for its
/// heavier heads, stems and beams and its sized braces; the layout's constants were measured
/// with it (README, "Fonts and output"). Bravura stays selectable through [`engrave_with_font`].
pub const DEFAULT_FONT: font::MusicFont = font::MusicFont::Emmentaler;

/// Engraves Ariolos source with the default music font ([`DEFAULT_FONT`], Emmentaler): front
/// end, notation and layout. Draw the result with the same font (`DEFAULT_FONT.font()`). `Ok`
/// carries the front end's warnings (things skipped on purpose) and the spans nothing ends
/// ([`layout::unterminated`]); `Err` is the front end's first refusal.
pub fn engrave(source: &str, opts: &layout::Options) -> Result<(scene::Engraving, Vec<Error>), Error> {
    engrave_with_font(source, opts, DEFAULT_FONT)
}

/// [`engrave`] with a chosen music font. The choice lives here, not in [`layout::Options`]: the
/// layout takes the parsed [`font::Font`] itself. Draw the result with the same font
/// (`choice.font()`).
pub fn engrave_with_font(
    source: &str,
    opts: &layout::Options,
    choice: font::MusicFont,
) -> Result<(scene::Engraving, Vec<Error>), Error> {
    let (piece, mut warnings) = front::build(source)?;
    warnings.extend(layout::unterminated(&piece));
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, choice.font(), opts);
    Ok((eng, warnings))
}
