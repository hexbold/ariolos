//! The transforms, in order (T0 guard and T1 read are `guard` and `read`).
//! Each rewrites [`Doc::score`] in place, records every change in [`Doc::report`] (`ly.*`
//! codes, bars, identifier details) and refuses what it cannot place with a code. A transform
//! makes only known rewrites; the self-check after `emit` is the gate.
//!
//! Every transform has the signature [`Transform`]: `Ok` also when it found nothing to do,
//! `Err(LyError::Refused(..))` with its issues (placed by `stream.label`, context id or line).
//! A file that is already strict must pass every transform unchanged (the identity test).

use crate::ir::Doc;
use crate::LyError;

pub mod bars;
pub mod comments;
pub mod file;
pub mod heads;
pub mod layout;
pub mod parts;
pub mod pitch;
pub mod slurs;
pub mod spelling;
pub mod staves;
pub mod ties;
pub mod tree;
pub mod unfold;
pub(crate) mod visit;
pub mod voices;

/// One transform.
pub type Transform = fn(&mut Doc<'_>) -> Result<(), LyError>;

/// The transforms by name, in the order they run.
pub const ORDER: &[(&str, Transform)] = &[
    // First: it finds comments by their tokens in the source, which only the model as read
    // follows.
    ("line_comments", comments::line_comments),
    // On the model as read too: the source order of the bar variables decides.
    ("stream_banners", comments::stream_banners),
    ("tree", tree::apply),
    ("unfold", unfold::apply),
    // After `unfold`: a `\transpose` around bar references transposes bars that `unfold`
    // has made its own (a bar used again is a copy by then).
    ("pitch", pitch::apply),
    ("heads", heads::apply),
    // After `heads`: assemblies are plain lists of bar references, so a bar's successor in its
    // stream is known.
    ("ties", ties::apply),
    ("staves", staves::apply),
    ("parts", parts::apply),
    ("spelling", spelling::apply),
    ("slurs", slurs::apply),
    ("voices", voices::apply),
    ("layout", layout::apply),
    ("file", file::apply),
    ("comments", comments::apply),
];

/// Runs every transform in [`ORDER`]; stops at the first refusal, whose issues get the line
/// of their place where they have none and are put in source order.
pub fn run(doc: &mut Doc<'_>) -> Result<(), LyError> {
    for (_, transform) in ORDER {
        if let Err(mut e) = transform(doc) {
            if let LyError::Refused(v) = &mut e {
                visit::fill_lines(doc.source, v);
                v.sort_by_key(|i| i.line.unwrap_or(u32::MAX));
            }
            return Err(e);
        }
    }
    Ok(())
}
