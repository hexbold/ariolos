//! T9c, voices: a voice of a `<< { } \\ { } >>` that ends before the longest one of its group
//! gets spacers up to there. LilyPond stops such a voice without a word; strict notation wants
//! the silence written.
//!
//! The notes stay as they are, also in LilyPond's MIDI. There a voice that stops early forgets
//! its dynamic, and one that goes on in spacers keeps it into the next bar, as ours always does.
//!
//! Report: `ly.voices_filled` (bars, details `stream.label`). Refusals: none.

use ariolos_musicxml::q::Q;
use ariolos_score::model::{Bar, DrumMode, Duration, Group, Item, Spacing, StructuredBar};

use crate::ir::Doc;
use crate::transforms::tree::{dur_len, len};
use crate::transforms::unfold::duration_of;
use crate::transforms::visit;
use crate::LyError;

/// More spacers than this are written as one scaled spacer.
const MAX_SPACERS: usize = 8;

/// The spacers that last `gap`: plain values, the longest first, or one scaled spacer when
/// these do not add up to it (after an incomplete tuplet).
fn spacers(gap: Q) -> Option<Vec<Duration>> {
    let mut out = Vec::new();
    let mut left = gap;
    'value: while left > Q::ZERO {
        for base in [1, 2, 4, 8, 16, 32, 64, 128] {
            let d = duration_of(Q::new(1, base).ok()?)?;
            let l = dur_len(&d)?;
            if l <= left {
                if out.len() == MAX_SPACERS {
                    return Some(vec![duration_of(gap)?]);
                }
                out.push(d);
                left = left.sub(l).ok()?;
                continue 'value;
            }
        }
        return Some(vec![duration_of(gap)?]);
    }
    Some(out)
}

/// Fills the short voices of `group`; whether there were any.
fn fill(group: &mut Group) -> bool {
    let voice = |it: &Item| matches!(it, Item::Seq(_));
    if !group.items.iter().any(|i| matches!(i, Item::VoiceSep(_))) {
        return false;
    }
    let lengths: Option<Vec<Q>> = group.items.iter().filter(|i| voice(i)).map(len).collect();
    let Some(longest) = lengths.and_then(|l| l.into_iter().max()) else {
        return false;
    };
    let mut filled = false;
    for it in &mut group.items {
        let gap = len(it).and_then(|l| longest.sub(l).ok());
        let Item::Seq(v) = it else { continue };
        let Some(rests) = gap.filter(|g| *g > Q::ZERO).and_then(spacers) else {
            continue;
        };
        let skip = |dur| Item::Skip(Spacing { dur, post: None });
        v.items.extend(rests.into_iter().map(skip));
        filled = true;
    }
    filled
}

/// Fills the short voices anywhere in `items`; whether there were any.
fn fill_all(items: &mut Vec<Item>) -> bool {
    let mut filled = false;
    visit::lists(items, &mut |list| {
        for it in list.iter_mut() {
            if let Item::Sim(g) = it {
                filled |= fill(g);
            }
        }
    });
    filled
}

/// The music of a drum bar the model keeps as text (one with voices), `None` when it is not
/// one `\drummode { … }` or needs what stands before it (a note without a duration).
fn drum_music(lily: &str) -> Option<Vec<Item>> {
    if !lily.trim_start().starts_with("\\drummode") {
        return None;
    }
    let mut read = ariolos_score::parse_export(&format!("bar.1 = {lily}\n")).ok()?;
    match read.text_bars.pop()?.items.pop()? {
        Item::Mode(m) => match *m.music {
            Item::Seq(g) => Some(g.items),
            _ => None,
        },
        _ => None,
    }
}

/// See the module documentation.
pub fn apply(doc: &mut Doc<'_>) -> Result<(), LyError> {
    let mut found: Vec<(String, String)> = Vec::new();
    for m in &mut doc.score.measures {
        for (stream, bar) in m.bars.iter_mut() {
            let filled = match bar {
                Bar::Structured(b) => fill_all(&mut b.items),
                Bar::TextOnly(b) => {
                    let Some(mut items) = drum_music(&b.lily) else {
                        continue;
                    };
                    let filled = fill_all(&mut items);
                    if filled {
                        *bar = Bar::Structured(StructuredBar {
                            comments: b.comments.take(),
                            trailing_comment: b.trailing_comment.take(),
                            mode: Some(DrumMode),
                            items,
                        });
                    }
                    filled
                }
            };
            if filled {
                found.push((stream.clone(), m.label.clone()));
            }
        }
    }
    for (stream, label) in found {
        doc.report.add(
            "ly.voices_filled",
            Some(&label),
            Some(&format!("{stream}.{label}")),
        );
    }
    Ok(())
}
