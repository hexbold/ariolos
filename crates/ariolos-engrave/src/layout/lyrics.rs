//! Lyrics: syllables under their notes, hyphens and extender lines, verse lines below the
//! staff; spacing room for syllable widths.
//!
//! Rules (sources next to the constants; [lit] = Gould "Behind Bars", vocal music, from
//! memory):
//! - A syllable is centred on its note's main heads; a syllable sung to several notes (a
//!   melisma) starts at its first note's left edge, where it is sung, with its extender
//!   running right [lit].
//! - One baseline per verse and system, so a line of words reads level: 5.5 sp below the
//!   middle line, lower where notes, ties or slurs above the syllables need it (0.5 of white
//!   between their ink and each letter's top); further verses 2.8 sp below each other (the
//!   distances: reason open). Each glyph counts with
//!   its own ink box (an x-height letter comes closer than an ascender), against the notes'
//!   outlines.
//! - Hyphens: a short line centred in the gap between the syllables of a word, shortened in a
//!   narrow gap and left out below a least length; one per 8 sp of a long gap, so a long gap
//!   still reads as inside one word. A word broken across systems takes its hyphen at the end of the first
//!   [lit]. The spacing keeps every hyphen gap at least [`HYPHEN_GAP`], so hyphens are never
//!   dropped at natural spacing (LilyPond reserves 0.1 and drops them: "Twinkle", "fading",
//!   "evening"); that costs no system on the songs measured (see the constant).
//! - Extender lines (`__`) on the baseline from the syllable to the right edge of the
//!   melisma's last head, continued across a system break; none under a syllable sung to one
//!   note [lit] (LilyPond draws a 1.5 sp stub there). The spacing gives a melisma's extender at
//!   least [`EXTENDER_MIN`] inside a measure (LilyPond leaves 0.3 sp stubs between tight notes).
//! - Spacing ([`rods`]): neighbouring syllables of a line keep the word gap
//!   ([`WORD_GAP`]) or the hyphen gap, inside a measure and across a bar line into the next
//!   measure's first note, with no air added at natural width ([`ROD_BREATH`]): those gaps are
//!   already the white between the words, and more would widen every line that words rule
//!   (a song about 6 % wider in one line with the spacing's usual 0.35 per rod, other rules
//!   unchanged); syllables may stand
//!   under bar lines, so a bar line does not widen the bars that words rule. The last
//!   syllable of the piece stays inside the final bar line; the last syllable of a system
//!   moves left into the staff where it would stick out (as far as its gap to the syllable
//!   before allows).
//! - Where words widen the gaps of short notes, every gap of the measure ruled by a longer
//!   duration gets that width and half of its own natural lead, less a tolerance
//!   ([`INVERSION_TOLERANCE`]), so a longer note never gets far less space than a shorter one
//!   (Gould: the rhythm stays readable under the text; LilyPond widens only the gaps under the
//!   words, so sixteenths carrying words end up far wider than the eighths and the half note
//!   after them). The tolerance lets mild inversions pass (a quarter 2 sp narrower than the
//!   eighth after it: common in engraved vocal music, and evening them out would widen the
//!   line) and catches only strong ones. Equal
//!   notes are not evened out: one long word would widen a whole bar.

use std::collections::HashMap;

use crate::font::Font;
use crate::ir::{EventKind, EventRef, Piece, Syllable};
use crate::text::{self, Face};
use crate::scene::{Addr, Item, Role, Shape, SyllablePart, Target, TextAnchor, TextStyle};
use crate::smufl::{LYRICS_ELISION, LYRICS_ELISION_NARROW, NOTEHEAD_BLACK};

use super::columns::{MeasureColumns, NoteLayout};
use super::spacing::{bar_width, duration_space, BAR_NOTE_MIN, NOTE_BAR_REDUCE};
use super::system::Skyline;
use super::view::{PlacedNote, SystemView};

/// Lyric text size, em in sp: one step (2^(1/6)) larger than the text size (12.35 pt at a
/// 20 pt staff of 5 pt per space), as the words are read while singing; the step is LilyPond's
/// default (`LyricText.font-size` 1).
pub const LYRIC_SIZE: f32 = 2.47;
/// Staff y of the first verse's baseline at least: 5.5 sp below the middle line (reason
/// open).
pub const BASELINE: f32 = 7.5;
/// White between the staff's ink and the tops of the letters, so the words never touch the
/// notes; the amount: reason open.
pub const STAFF_PAD: f32 = 0.5;
/// White between the words and the ink of the next staff down: more than the 1.0 notes keep
/// ([`super::system::STAFF_PADDING`]), so the words read with their own staff, not the next;
/// used by the staff distances ([`super::system`]).
pub const NEXT_STAFF_PAD: f32 = 1.5;
/// Baseline to baseline of two verses (reason open).
pub const VERSE_DISTANCE: f32 = 2.8;
/// Least white between two words (reason open).
pub const WORD_GAP: f32 = 0.45;
/// A verse number is separate from the sung words; bold weight and one space of white let
/// the singer find the verse without reading its number as part of the first word (the
/// amount equals LilyPond's `StanzaNumber.padding`).
pub const STANZA_PAD: f32 = 1.0;
/// A label starts after the measure's prefatory signs, with the word gap before its ink.
pub const STANZA_START_PAD: f32 = WORD_GAP;
/// Least white between two syllables joined by a hyphen: room for a hyphen of about 0.4 and
/// its white on both sides, so every hyphen stays visible (a word whose hyphens vanish reads as
/// separate words). Measured on the lyric fixtures: 0.1, 0.45 and 0.6 give the same systems;
/// 0.6 costs 0.5 sp per hyphen of a tight word.
pub const HYPHEN_GAP: f32 = 0.6;
/// The line drawn between the syllables of a word: the text font's own hyphen at the lyric
/// size, so it has the weight and height the reader knows from the letters beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hyphen {
    /// Length and thickness of the glyph's ink.
    pub len: f32,
    pub thickness: f32,
    /// Height of its middle above the baseline.
    pub rise: f32,
    /// Least white to the syllables: the glyph's side bearing.
    pub pad: f32,
    /// Least length drawn: half as long again as thick; shorter, it reads as a dot.
    pub min: f32,
}

pub fn hyphen() -> Hyphen {
    let font = Face::of(TextStyle::Regular).font();
    let [x0, y0, x1, y1] = font.glyph('-').and_then(|id| font.glyph_box(id)).unwrap_or([0.04, 0.2, 0.29, 0.28]);
    let thickness = (y1 - y0) * LYRIC_SIZE;
    Hyphen {
        len: (x1 - x0) * LYRIC_SIZE,
        thickness,
        rise: (y0 + y1) / 2.0 * LYRIC_SIZE,
        pad: x0.max(0.0) * LYRIC_SIZE,
        min: 1.5 * thickness,
    }
}

/// One hyphen per this much of a gap, spread evenly: no point of a long gap is further than
/// 6 sp, a staff and a half, from a hyphen, so the gap still reads as inside one word.
pub const HYPHEN_PERIOD: f32 = 8.0;
/// White from a syllable to its extender line: little, so the line reads as the syllable's
/// continuation.
pub const EXTENDER_PAD: f32 = 0.08;
/// White from an extender line to the next syllable.
pub const EXTENDER_END_GAP: f32 = 0.3;
/// Least extender length the spacing keeps inside a measure.
pub const EXTENDER_MIN: f32 = 1.0;
/// Shorter extenders are left out (a stub under a letter reads as an underline).
pub const EXTENDER_DRAWN: f32 = 0.5;
/// Air the spacing adds to a syllable rod at natural width: none, the word and hyphen gaps are
/// the white the words keep, and more would widen every line that words rule.
pub const ROD_BREATH: f32 = 0.0;
/// Widening by words below this is not passed on to the other gaps of the measure.
const EVEN_MIN: f32 = 0.25;
/// Share of its natural lead over a shorter note that a longer note keeps when the shorter
/// one is widened by words.
const LONGER_SHARE: f32 = 0.5;
/// How much narrower than a widened shorter note a longer note may stay (less half its own
/// natural lead): a mild inversion under words is common in engraved vocal music (a quarter
/// 2.1 sp narrower than the eighth after it); a strong one (a run of sixteenths with whole
/// words before eighths) is not. Measured with [`HYPHEN_GAP`] 0.6: 1.2 made a song 2.6 %
/// wider than 2.5 does and cost it a system once the later systems' names stand in the margin
/// (6 systems instead of 5); from 2.5 it keeps the systems it has without any evening.
pub const INVERSION_TOLERANCE: f32 = 2.5;

#[derive(Debug)]
enum LyricRun<'a> {
    Text(&'a str),
    Elision(u32),
}

/// One syllable's pieces on one baseline, shared by measuring and drawing.
struct SyllableRuns<'a> {
    runs: Vec<(f32, LyricRun<'a>)>,
    width: f32,
}

/// Text keeps the font's advances and kerning inside words. A space inside one syllable has
/// the same gap as two neighbouring words on different notes; the font's wider space must
/// not make a word boundary look different merely because both words share a note.
fn append_words<'a>(text: &'a str, runs: &mut Vec<(f32, LyricRun<'a>)>, x: &mut f32) {
    let mut start = 0;
    for (i, ch) in text.char_indices() {
        if !ch.is_whitespace() {
            continue;
        }
        if start < i {
            let word = &text[start..i];
            runs.push((*x, LyricRun::Text(word)));
            *x += text::measure(word, LYRIC_SIZE, TextStyle::Regular);
        }
        *x += WORD_GAP;
        start = i + ch.len_utf8();
    }
    if start < text.len() || text.is_empty() {
        let word = &text[start..];
        runs.push((*x, LyricRun::Text(word)));
        *x += text::measure(word, LYRIC_SIZE, TextStyle::Regular);
    }
}

fn syllable_runs<'a>(text: &'a str, font: &Font) -> SyllableRuns<'a> {
    let parts: Vec<&str> = text.split('~').collect();
    let mut narrow = vec![false; parts.len().saturating_sub(1)];
    // A pair around one letter is short, so the connectors do not dominate that letter.
    // The notation's `~[^.]~` convention takes disjoint pairs; a period is punctuation,
    // not a one-letter word, and retains the full sign.
    let mut i = 1;
    while i + 1 < parts.len() {
        if parts[i].chars().count() == 1 && parts[i] != "." {
            narrow[i - 1] = true;
            narrow[i] = true;
            i += 2;
        } else {
            i += 1;
        }
    }
    let mut runs = Vec::new();
    let mut x = 0.0;
    for (i, part) in parts.iter().enumerate() {
        append_words(part, &mut runs, &mut x);
        if i < narrow.len() {
            let code = if narrow[i] { LYRICS_ELISION_NARROW } else { LYRICS_ELISION };
            let b = font.bbox(code).expect("the lyric elision glyph is in both bundled fonts");
            let gap = b.x1 - b.x0 + WORD_GAP;
            runs.push((x + gap / 2.0 - (b.x0 + b.x1) / 2.0, LyricRun::Elision(code)));
            x += gap;
        }
    }
    SyllableRuns { runs, width: x }
}

/// Width of a syllable in the default music font, sp. The layout uses its chosen font for
/// the elision signs; text words use the text font's advances and kerning.
pub fn text_width(text: &str) -> f32 {
    syllable_runs(text, crate::DEFAULT_FONT.font()).width
}

/// The ink box of every glyph of a syllable that starts at x 0: (left, right, height above
/// the baseline), sp.
fn text_tops(text: &str, style: TextStyle) -> Vec<(f32, f32, f32)> {
    let font = Face::of(style).font();
    text::run(text, style)
        .glyphs
        .iter()
        .filter_map(|g| {
            let [x0, _, x1, y1] = font.glyph_box(g.id)?;
            (y1 > 0.0).then_some(((g.x + x0) * LYRIC_SIZE, (g.x + x1) * LYRIC_SIZE, y1 * LYRIC_SIZE))
        })
        .collect()
}

fn glyph_tops(text: &str, font: &Font) -> Vec<(f32, f32, f32)> {
    syllable_runs(text, font).runs.iter().flat_map(|(x, run)| match run {
        LyricRun::Text(t) => text_tops(t, TextStyle::Regular).into_iter().map(|(a, b, top)| (x + a, x + b, top)).collect(),
        // Music-font boxes, like the scene, have y down. A connector below the baseline
        // needs room below the verse, not between the verse and its notes.
        LyricRun::Elision(code) => font.bbox(*code).filter(|b| b.y0 < 0.0)
            .map(|b| vec![(x + b.x0, x + b.x1, -b.y0)]).unwrap_or_default(),
    }).collect()
}

fn stanza_left(s: &Syllable) -> f32 {
    s.stanza.as_ref().filter(|t| !t.trim().is_empty()).map_or(0.0, |t| -STANZA_PAD - text::measure(t, LYRIC_SIZE, TextStyle::Bold))
}

/// Left and right edge of a syllable relative to its note's column x: centred on the main
/// heads, or starting at their left edge for a melisma.
fn syllable_span(s: &Syllable, note: &NoteLayout, font: &Font) -> (f32, f32) {
    let w = syllable_runs(&s.text, font).width;
    let main = note.heads.iter().filter(|h| !h.displaced);
    let (l, r) = main.fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), h| (l.min(h.x), r.max(h.x + h.width)));
    let (l, r) = if l.is_finite() { (l, r) } else { (0.0, 1.2) };
    if s.melisma() {
        (l, l + w)
    } else {
        let c = (l + r) / 2.0;
        (c - w / 2.0, c + w / 2.0)
    }
}

/// Right edge of a note's heads relative to its column x.
fn heads_right(note: &NoteLayout) -> f32 {
    note.heads.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max).max(0.0)
}

/// A syllable as placed in the system: index in its line, edges, its note.
struct Placed<'a> {
    index: usize,
    x0: f32,
    x1: f32,
    note: PlacedNote<'a>,
}

/// Items to add to the system, each with its staff set, in staff coordinates. Runs after
/// slurs and tuplets and before marks, so dynamics can move above a staff with lyrics.
pub fn draw(view: &SystemView) -> Vec<Item> {
    let piece = view.ctx.piece;
    if piece.lyrics.is_empty() {
        return Vec::new();
    }
    let font = view.ctx.font;
    let staves = piece.staves.len().max(1);
    let mut out = Vec::new();
    let mut order: Vec<usize> = (0..piece.lyrics.len()).collect();
    order.sort_by_key(|&i| (piece.lyrics[i].staff, piece.lyrics[i].verse, i));
    let mut skylines: HashMap<usize, Skyline> = HashMap::new();
    // Baseline of the previous line under each staff.
    let mut last_base: HashMap<usize, f32> = HashMap::new();
    let in_system = |r: &EventRef| (view.first..=view.last).contains(&r.measure);
    let continues = |s: &Syllable| s.at.measure < view.first && s.last.measure >= view.first;
    let thickness = font.defaults().lyric_line_thickness;
    for li in order {
        let line = &piece.lyrics[li];
        let staff = line.staff.min(staves - 1);
        let mut placed: Vec<Placed> = line
            .syllables
            .iter()
            .enumerate()
            .filter(|(_, s)| in_system(&s.at))
            .filter_map(|(index, s)| {
                let n = *view.note(s.at.measure, s.at.voice, s.at.event)?;
                let (a, b) = syllable_span(s, n.note, font);
                Some(Placed { index, x0: n.x + a, x1: n.x + b, note: n })
            })
            .collect();
        if placed.is_empty() && !line.syllables.iter().any(continues) {
            continue;
        }
        // The last syllable stays inside the staff lines: moved left as far as the gap to the
        // syllable before it allows (the spacing keeps that gap only inside measures).
        if let Some(last) = placed.len().checked_sub(1) {
            let over = placed[last].x1 - view.width;
            if over > 0.0 {
                let room = match last.checked_sub(1).map(|i| &placed[i]) {
                    Some(p) => {
                        let gap = if line.syllables[p.index].hyphen { HYPHEN_GAP } else { WORD_GAP };
                        (placed[last].x0 + stanza_left(&line.syllables[placed[last].index]) - p.x1 - gap).max(0.0)
                    }
                    None if stanza_left(&line.syllables[placed[last].index]) < 0.0 => {
                        (placed[last].x0 + stanza_left(&line.syllables[placed[last].index]) - view.line_start).max(0.0)
                    }
                    None => over,
                };
                let d = over.min(room);
                placed[last].x0 -= d;
                placed[last].x1 -= d;
            }
        }

        // ---- baseline
        // The staff's ink by glyph outlines (a sharp's thin lower stems, not its box), so the
        // words come as close as the real ink allows.
        let sky = skylines.entry(staff).or_insert_with(|| {
            let items: Vec<Item> = view.drawn.get(staff).into_iter().flatten().cloned().collect();
            Skyline::of(&items, font, view.width)
        });
        let mut base = match last_base.get(&staff) {
            Some(b) => b + VERSE_DISTANCE,
            None => BASELINE,
        };
        for p in &placed {
            let s = &line.syllables[p.index];
            let mut tops = glyph_tops(&s.text, font);
            if let Some(label) = s.stanza.as_ref().filter(|t| !t.trim().is_empty()) {
                let x = stanza_left(s);
                tops.extend(text_tops(label, TextStyle::Bold).into_iter().map(|(a, b, t)| (a + x, b + x, t)));
            }
            for (a, b, top) in tops {
                let ink = sky.bottom_between(p.x0 + a, p.x0 + b, f32::NEG_INFINITY);
                if ink.is_finite() {
                    base = base.max(ink + STAFF_PAD + top);
                }
            }
        }
        last_base.insert(staff, base);

        // ---- syllables
        for p in &placed {
            let s = &line.syllables[p.index];
            for (dx, run) in syllable_runs(&s.text, font).runs {
                let shape = match run {
                    LyricRun::Text(t) => Shape::Text {
                        text: t.to_string(), x: p.x0 + dx, y: base, size: LYRIC_SIZE,
                        style: TextStyle::Regular, anchor: TextAnchor::Start,
                    },
                    LyricRun::Elision(code) => Shape::Glyph { code, x: p.x0 + dx, y: base, scale: 1.0 },
                };
                out.push(Item {
                    shape, role: Role::Lyric, element: p.note.element, staff: Some(staff as u16),
                    addr: syllable(li, p.index, SyllablePart::Text),
                });
            }
            if let Some(label) = s.stanza.as_ref().filter(|t| !t.trim().is_empty()) {
                out.push(Item {
                    shape: Shape::Text {
                        text: label.clone(), x: p.x0 - STANZA_PAD, y: base, size: LYRIC_SIZE,
                        style: TextStyle::Bold, anchor: TextAnchor::End,
                    },
                    role: Role::Lyric, element: p.note.element, staff: Some(staff as u16),
                    addr: syllable(li, p.index, SyllablePart::Stanza),
                });
            }
        }

        // ---- hyphens and extenders
        let find = |index: usize| placed.iter().find(|p| p.index == index);
        let line_item = |x0: f32, x1: f32, y: f32, width: f32, element: Option<u32>, addr: Addr| Item {
            shape: Shape::Line { x0, y0: y, x1, y1: y, width },
            role: Role::Lyric,
            element,
            staff: Some(staff as u16),
            addr,
        };
        for (i, s) in line.syllables.iter().enumerate() {
            let here = find(i);
            if s.hyphen {
                // To the next syllable, or to the line's end when the word goes on in the next
                // system.
                let span = match (here, find(i + 1), line.syllables.get(i + 1)) {
                    (Some(p), Some(q), _) => Some((p.x1, q.x0 + stanza_left(&line.syllables[q.index]))),
                    (Some(p), None, Some(n)) if n.at.measure > view.last => {
                        Some((p.x1, view.line_end.min(p.x1 + 2.0 * HYPHEN_GAP).max(p.x1)))
                    }
                    _ => None,
                };
                if let Some((a, b)) = span {
                    let gap = b - a;
                    let h = hyphen();
                    let len = h.len.min(gap - 2.0 * h.pad);
                    if len >= h.min {
                        let count = ((gap / HYPHEN_PERIOD).round() as usize).max(1);
                        let element = here.and_then(|p| p.note.element);
                        for j in 0..count {
                            let c = a + gap * (2 * j + 1) as f32 / (2 * count) as f32;
                            let addr = syllable(li, i, SyllablePart::Hyphen);
                            out.push(line_item(c - len / 2.0, c + len / 2.0, base - h.rise, h.thickness, element, addr));
                        }
                    }
                }
            }
            if s.extender && s.melisma() && (here.is_some() || continues(s)) {
                let x0 = match here {
                    Some(p) => p.x1 + EXTENDER_PAD,
                    None => view.line_start,
                };
                let mut x1 = if s.last.measure > view.last {
                    view.line_end
                } else {
                    match view.note(s.last.measure, s.last.voice, s.last.event) {
                        Some(n) => n.x + heads_right(n.note),
                        None => continue,
                    }
                };
                if let Some(q) = find(i + 1) {
                    x1 = x1.min(q.x0 + stanza_left(&line.syllables[q.index]) - EXTENDER_END_GAP);
                }
                if x1 - x0 >= EXTENDER_DRAWN {
                    let element = here.and_then(|p| p.note.element);
                    // A continued extender (none of its syllable here) keeps the syllable's address.
                    out.push(line_item(x0, x1, base - thickness / 2.0, thickness, element, syllable(li, i, SyllablePart::Extender)));
                }
            }
        }
    }
    out
}

/// The address of syllable `index` of lyric line `line`.
fn syllable(line: usize, index: usize, part: SyllablePart) -> Addr {
    Addr::of(Target::Syllable { line: line as u16, syllable: index as u32, part })
}

/// Verse labels keep their left edge inside the measure's body. At a line start the body
/// follows clef, key and time, so even a two-digit label clears all prefatory signs and the
/// instrument name. Inside a line this also leaves room after the preceding bar line.
pub fn start_rods(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> Vec<(usize, f32)> {
    let mut out = Vec::new();
    for s in piece.lyrics.iter().flat_map(|l| &l.syllables)
        .filter(|s| s.at.measure == k && s.stanza.as_ref().is_some_and(|t| !t.trim().is_empty())) {
        for (ci, c) in cols.columns.iter().enumerate() {
            if let Some(note) = c.notes.iter().find(|n| n.voice == s.at.voice && n.event == s.at.event) {
                let (left, _) = syllable_span(s, note, font);
                out.push((ci, STANZA_START_PAD - left - stanza_left(s)));
                break;
            }
        }
    }
    out
}

/// Least distances between the columns of measure `k` `(a, b, distance)` so syllables do not
/// collide ([`super::spacing::add_rods`]). Column `b` equal to the number of columns stands
/// for the body's end: a syllable on the measure's last note keeps its gap to one on the next
/// measure's first note (beyond the bar line and the least gap before that note).
pub fn rods(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> Vec<(usize, usize, f32)> {
    if piece.lyrics.is_empty() {
        return Vec::new();
    }
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let mut at: HashMap<(usize, usize), (usize, &NoteLayout)> = HashMap::new();
    for (ci, c) in cols.columns.iter().enumerate() {
        for n in &c.notes {
            at.insert((n.voice, n.event), (ci, n));
        }
    }
    let end = cols.columns.len();
    let head = font.bbox(NOTEHEAD_BLACK).map_or(1.2, |b| b.x1 - b.x0);
    let mut rods = Vec::new();
    for line in &piece.lyrics {
        let s = &line.syllables;
        for (i, a) in s.iter().enumerate() {
            if a.at.measure != k {
                continue;
            }
            let Some(&(ca, na)) = at.get(&(a.at.voice, a.at.event)) else { continue };
            let (_, ar) = syllable_span(a, na, font);
            let gap = if a.hyphen { HYPHEN_GAP } else { WORD_GAP };
            match s.get(i + 1) {
                Some(b) if b.at.measure == k => {
                    if let Some(&(cb, nb)) = at.get(&(b.at.voice, b.at.event)) {
                        let (bl, _) = syllable_span(b, nb, font);
                        let bl = bl + stanza_left(b);
                        if cb > ca {
                            rods.push((ca, cb, ar + gap - bl));
                        }
                    }
                }
                Some(b) if b.at.measure == k + 1 => {
                    // On the next measure's first note: its left edge estimated from a black
                    // head at the column x; the bar line and the least gap to the note lie
                    // between.
                    let first = piece
                        .measures
                        .get(k + 1)
                        .and_then(|nm| nm.voices.get(b.at.voice))
                        .and_then(|vm| vm.events.get(b.at.event))
                        .is_some_and(|e| e.onset.is_zero() && matches!(e.kind, EventKind::Chord(_)));
                    if first {
                        let w = syllable_runs(&b.text, font).width;
                        let bl = (if b.melisma() { 0.0 } else { head / 2.0 - w / 2.0 }) + stanza_left(b);
                        // A verse label starts after the bar line ([`start_rods`]).
                        let labelled = b.stanza.as_ref().is_some_and(|t| !t.trim().is_empty());
                        let left = (bl + BAR_NOTE_MIN).max(if labelled { STANZA_START_PAD } else { f32::MIN });
                        rods.push((ca, end, ar + gap - left - bar_width(m.bar_end, font)));
                    }
                }
                None if k + 1 == piece.measures.len() => rods.push((ca, end, ar)),
                _ => {}
            }
            // Room for a visible extender when the melisma ends in this measure.
            if a.extender && a.melisma() && a.last.measure == k {
                if let Some(&(cl, nl)) = at.get(&(a.last.voice, a.last.event)) {
                    if cl > ca {
                        rods.push((ca, cl, ar + EXTENDER_PAD + EXTENDER_MIN - heads_right(nl)));
                    }
                }
            }
        }
    }
    rods.retain(|r| r.2 > 0.0);
    even_rods(cols, &mut rods);
    rods
}

/// Keeps longer notes about as wide as shorter ones that words widened: `rods` holds the
/// syllable rods; a rod is added for every gap of the measure ruled by a longer duration than
/// a widened gap: that gap's width plus [`LONGER_SHARE`] of its own natural lead over it, less
/// [`INVERSION_TOLERANCE`]. Gaps as the spacing makes them at density 1 (`space(d) * dt / d`,
/// Gourlay), grace columns left out.
fn even_rods(cols: &MeasureColumns, rods: &mut Vec<(usize, usize, f32)>) {
    let c = &cols.columns;
    let n = c.len();
    if n < 2 {
        return;
    }
    // Per gap from column i to the next (or to the body's end): ruling duration and ideal.
    let gaps: Vec<Option<(f64, f32)>> = (0..n)
        .map(|i| {
            let next = if i + 1 < n { c[i + 1].time } else { cols.length };
            let dt = next - c[i].time;
            if dt <= 0.0 || c[i].grace > 0 || (i + 1 < n && c[i + 1].grace > 0) {
                return None;
            }
            let d = c[i].shortest.filter(|&d| d > 0.0).unwrap_or(dt);
            let base = duration_space(d) * (dt / d) as f32 - if i + 1 == n { NOTE_BAR_REDUCE } else { 0.0 };
            Some((d, base))
        })
        .collect();
    // Gaps widened by the words: (ruling duration, natural width, widened width), per gap.
    let mut wide: Vec<(f64, f32, f32)> = Vec::new();
    for &(a, b, need) in rods.iter() {
        if b >= n || b <= a {
            continue;
        }
        let span: Option<Vec<(f64, f32)>> = (a..b).map(|i| gaps[i]).collect();
        let Some(span) = span else { continue };
        let k = span.len() as f32;
        let natural: f32 = span.iter().map(|g| g.1).sum::<f32>() / k;
        let ruling = span.iter().map(|g| g.0).fold(f64::INFINITY, f64::min);
        if need / k - natural > EVEN_MIN {
            wide.push((ruling, natural, need / k));
        }
    }
    // A gap of a longer note: at least the widened gap and half its own natural lead over it.
    for (i, g) in gaps.iter().enumerate() {
        let Some((d, base)) = *g else { continue };
        let need = wide
            .iter()
            .filter(|w| w.0 < d * (1.0 - 1e-9))
            .map(|w| w.2 + LONGER_SHARE * (base - w.1).max(0.0) - INVERSION_TOLERANCE)
            .fold(0.0f32, f32::max);
        if need > base {
            rods.push((i, i + 1, need));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::MusicFont;

    #[test]
    fn elisions_below_the_baseline_do_not_push_the_verse_away_from_its_notes() {
        for choice in MusicFont::ALL {
            for (words, letters) in [("i~i", 2), ("i~i~i", 3)] {
                let tops = glyph_tops(words, choice.font());
                // Each i has ink above the baseline. The full and short connectors sit
                // below it and must add no obstacle to the clearance above the verse.
                assert_eq!(tops.len(), letters, "{choice:?}: {words}: {tops:?}");
                let height = text::extent("i", LYRIC_SIZE, TextStyle::Regular).ascent;
                assert!(tops.iter().all(|&(_, _, top)| (top - height).abs() < 1e-5));
            }
        }
    }
}
