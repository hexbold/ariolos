//! Horizontal spacing of one measure: springs and rods, and the widths of prefatory items
//! (clef, key and time signatures) at a line start, inside a line and at a line end.
//!
//! Model (Gourlay 1987):
//! a spring between every two neighbouring columns with an ideal length from the durations,
//! a minimum length (rod) from the glyphs, and a flexibility. One force F stretches or
//! compresses a whole line: `len(F) = max(min, ideal + F * flex)`, with a second, smaller
//! flexibility after a dot when F is negative. Below [`GIVE_FORCE`], where a line fits no
//! other way (a bar alone wider than its line at its rods), the rods that keep white after a
//! dot give way ([`Spring::hard`]). Neither rule after a dot costs a page but the white before
//! a sign, since a dot nearer a sign reads with it: a measure is also spaced with that white
//! alone ([`DotRules::Signs`]), which the lines squeezed hardest of a breaking that saves a
//! page only that way give way to (`paged_systems` in `layout/mod.rs`).
//!
//! - Ideal length of the gap after a column: `space(d) * dt / d`, where `dt` is the time to
//!   the next column and `d` the shortest duration sounding at the column (Gourlay's rule,
//!   LilyPond's `shortest-playing-duration`).
//! - `space(d)` is a fixed table ([`duration_space`]), so an edit never respaces other
//!   measures.
//! - Flexibility: the white space stretches, the notehead does not (`ideal - head width`,
//!   at least a quarter of the ideal, so no gap is rigid and a gap nearly filled by its ink
//!   still takes its share of a line's stretch). Compressed, a gap gives
//!   as much, but a gap after an augmentation dot gives up white only: the ideal less all
//!   ink in it (head, dot, the next column's accidentals). So a gap that a dot and a sign
//!   nearly fill does not fall to its rod while the gaps beside it have barely moved.
//! - Heads on the far side of a stem (seconds) widen the note: their width adds to the
//!   ideal. Where flags, dots or accidentals nearly fill the rhythmic space the ideal keeps
//!   [`BREATH`] above the rod (Gould: extra space only where they do not fit).
//! - Evenness: in a run of equal gaps (same time step and same ruling duration) where at
//!   least a quarter of the gaps are widened by their rods (accidentals, dots), the run's
//!   total is shared out evenly, every gap keeping its rod (Renz 2002 4.5, "neighbourhood"
//!   evenness); where the rods hold at least a third of the gaps above the
//!   shared length, the others grow to the narrowest of those, so the run reads even (the
//!   dense table leaves little room to share). A lone accidental keeps its own wider gap.
//! - Optical stem corrections (Wanske, "Musiknotation"; Ross): the eye reads the distance of
//!   two notes from their stems as well as from their heads. Stems on opposite sides of their
//!   heads stand nearer than the heads (up then down) or farther (down then up), by about a
//!   head's width. The gap is set so that the heads' distance and the stems' distance,
//!   weighted [`STEM_WEIGHT`] where the stems stand beside each other over their whole
//!   length, give the duration's space ([`stem_correction`]). Not where a flag stands between
//!   the two stems. A down stem right after the bar line and an up stem right before it stand
//!   as a second straight line beside it and get up to [`BAR_STEM_CORRECTION`] more
//!   ([`bar_stem`]).
//! - Rods: right extent of a column plus left extent of the next on each staff plus
//!   [`COLUMN_PAD`]; after an augmentation dot at least [`DOT_NEXT_MIN`] of white, except in
//!   a bar too wide for its line at its rods: there the dot keeps only the ink's distance
//!   ([`give_way`]), and the bar stays inside its line where that is enough. A staff
//!   that skips columns gets a rod over several springs; it is met by stretching all those
//!   springs to the force at which the chain reaches the rod, so the
//!   extra space spreads in proportion to their flexibility (LilyPond `Simple_spacer` rods
//!   over several springs). So does a staff whose last column is not the
//!   measure's last, to the bar line ([`NOTE_BAR_MIN`] after its right extent). A whole-bar
//!   rest is a rod over the whole measure, met the same way.
//! - A hairpin that starts and ends inside the measure gets a rod over its columns:
//!   [`HAIRPIN_ROOM`] and half of the dynamic at each end, so it is never squeezed below its
//!   least length between its dynamics.
//! - Grace columns stand rigidly before their main column, [`GRACE_PAD`] of white between
//!   graces and [`GRACE_MAIN_PAD`] before the main note; the previous note keeps its whole
//!   rhythmic space up to the first grace, so the graces add room and take none from the
//!   rhythm before them.
//! - A clef change inside the measure adds its width and its gap to the note
//!   ([`super::columns::CLEF_NOTE_GAP`]) to the rhythmic space before the column it precedes
//!   (it takes no time, so it adds room rather than taking the note's), keeps [`CLEF_BEFORE`]
//!   of white from the ink before it, and is not evened out with its run. Arpeggios widen
//!   only the rod, like accidentals (Gould: extra space only where they do not fit).
//! - Bar line to the first column: ideal 0.9 to the head, at least 0.75: white that keeps
//!   the head clear of the line, little, as the bar line's own room is in the gap before it
//!   (exact value: reason open); an accidental, a head left of its stem, an arpeggio or a clef keeps 0.6 from the bar line,
//!   at least 0.5; ledger lines do not push the note away (they are thin, and in an orchestral
//!   score nearly every bar starts with a ledger line on some staff, so every bar would
//!   widen); nearly rigid ([`BAR_NOTE_FLEX`]), so a justified line puts its extra space
//!   between the notes, where it shows the rhythm. Last column to the bar line: the
//!   duration space less [`NOTE_BAR_REDUCE`], at least the note's right extent plus 0.8, so a
//!   bar line adds about one space to the gap it falls into: room for the line itself, so the
//!   notes on either side keep their rhythmic distance.
//! - Bar lines with a repeat start ([`ir::BarLine::starts_repeat`]) have two widths: inside a
//!   line the whole sign, at a line end only its line-end part ([`line_end_bar_width`]); the
//!   `.|:` then follows the next line's header ([`Prefatory::line_start_bar`]).

use crate::font::Font;
use crate::ir::{self, BarLine, Clef, Piece, TimeSig};
use crate::notation::{Dir, KeyAccidental, Notated, Sign};
use crate::scene::Role;
use crate::smufl::*;

use super::columns::{bbox, Column, MeasureColumns, NoteLayout};
use super::staff_y;

/// Minimum white space between the ink of two neighbouring columns on one staff: enough that
/// their ink never touches, little enough that a bar of 64 sixty-fourths fits a line
/// (MuseScore's `minNoteDistance` is 0.35).
pub const COLUMN_PAD: f32 = 0.18;
/// Bar line to the first notehead: white that keeps the head clear of the line, little, as the
/// bar line's own room is in the gap before it ([`NOTE_BAR_REDUCE`]); with a down stem after
/// the bar line [`BAR_STEM_CORRECTION`] adds to it. The value is LilyPond's default space from
/// a bar line to the next note (`BarLine.space-alist`, `next-note`).
pub const BAR_NOTE: f32 = 0.9;
pub const BAR_NOTE_MIN: f32 = 0.75;
/// Flexibility of the bar-to-first-note gap: almost rigid, so a justified line puts its extra
/// space between the notes, where it shows the rhythm.
pub const BAR_NOTE_FLEX: f32 = 0.1;
/// Bar line to an accidental (or another sign left of the heads: a head on the left of its
/// stem, an arpeggio, a clef) on the first column, so the sign never touches the line; at
/// least [`BAR_ACCIDENTAL_MIN`]; the exact value: reason open. Ledger lines do not count: they
/// are thin and stand about 0.6 from the bar line at [`BAR_NOTE`], and in an orchestral score
/// nearly every bar starts with a ledger line on some staff, so counting them would widen
/// nearly every bar.
pub const BAR_ACCIDENTAL: f32 = 0.6;
pub const BAR_ACCIDENTAL_MIN: f32 = 0.5;
/// Last note's right edge to the bar line, at least.
pub const NOTE_BAR_MIN: f32 = 0.8;
/// How much shorter than its duration space the last gap of a measure is: the bar line stands
/// almost a whole duration space after the last note, so a bar line adds about one space to
/// the gap it falls into: room for the line itself, so the notes on either side keep their
/// rhythmic distance.
pub const NOTE_BAR_REDUCE: f32 = 0.2;
/// A measure filled by one note or rest gets this much more, so it does not look cramped
/// beside fuller bars; the amount is LilyPond's default (`full-measure-extra-space`).
pub const FULL_MEASURE_EXTRA: f32 = 1.0;
/// Air kept above a rod in the ideal length: where flags, dots or chords nearly fill the
/// rhythmic space, the ideal is at least the rod plus this, so the line only reaches the
/// rod itself when it is compressed.
pub const BREATH: f32 = 0.35;
/// White right of an augmentation dot before the next column's ink on its staff, at least:
/// more than the dot keeps to its own head ([`super::columns::DOT_GAP`]), so a dot is never
/// read with the accidental or the head after it.
pub const DOT_NEXT_MIN: f32 = 0.4;
/// Air above the rod that a gap keeps when a run of equal gaps is evened out.
pub const EVEN_BREATH: f32 = 0.1;
/// White from a grace note to the next grace note and to its main note (MuseScore
/// `graceToGraceNoteDist` 0.3, `graceToMainNoteDist` 0.45; a little more before the main note,
/// where the grace's flag or slash curls towards its head).
pub const GRACE_PAD: f32 = 0.3;
pub const GRACE_MAIN_PAD: f32 = 0.5;
/// White before a clef change inside a measure, at least: more than the clef keeps to its own
/// note ([`super::columns::CLEF_NOTE_GAP`]), so it is read with the note after it.
pub const CLEF_BEFORE: f32 = 0.8;
/// White space on each side of a whole-bar rest, at least.
pub const MEASURE_REST_PAD: f32 = 1.5;
/// Weight of the stems' distance against the heads' distance in the gap between two notes
/// whose stems stand beside each other over their whole length: a fifth, so two opposite
/// stems move the notes by a fifth of a head's width, enough to even out the look of a line
/// of quarter notes that changes stem direction and less than any rod.
pub const STEM_WEIGHT: f32 = 0.2;
/// White added between a bar line and a stem beside its whole length: about what a round
/// head's outline leaves beside a straight line, so stem and head stand equally clear of it.
pub const BAR_STEM_CORRECTION: f32 = 0.17;
/// Length of a bar line on a five-line staff.
const BAR_LINE_LENGTH: f32 = 4.0;
/// Room a hairpin needs between the dynamics at its ends (or its notes), from head centre to
/// head centre beyond half of each dynamic: its least length and its gaps to the dynamics as
/// [`super::marks`] draws them (1.5 and 0.6 each), and a little air: with the dense duration
/// table two half notes under ff > p would otherwise not hold it.
pub const HAIRPIN_ROOM: f32 = 2.9;

/// Head-to-head space per duration (whole notes, sp): a fixed table, so an edit never
/// respaces other measures (a reference taken from each piece's commonest note would respace
/// the whole score on one edit). Calibrated on LilyPond 2.26's natural, one-line spacing of
/// the m1 fixtures with Emmentaler (README "Quality"); the density itself (eighth 2.5,
/// quarter 3.3, about a third more per doubling): reason open.
/// - Long notes a little roomier (whole / quarter 1.76), towards the √2 per doubling of
///   Gould's and Dorico's tables, which reads better where long and short notes mix.
/// - Sixteenths at 2.1, so a run of beamed sixteenths keeps 0.8 sp between black heads.
/// - Dotted values sit halfway between their neighbours.
const TABLE: [(f64, f32); 10] = [
    (1.0 / 32.0, 1.85),
    (1.0 / 16.0, 2.1),
    (3.0 / 32.0, 2.3),
    (1.0 / 8.0, 2.5),
    (3.0 / 16.0, 2.9),
    (1.0 / 4.0, 3.3),
    (3.0 / 8.0, 3.85),
    (1.0 / 2.0, 4.4),
    (3.0 / 4.0, 5.1),
    (1.0, 5.8),
];
/// Below the table: this much less per halving, down to [`SPACE_FLOOR`]; rods decide there.
const SPACE_PER_HALVING_BELOW: f32 = 0.2;
const SPACE_FLOOR: f32 = 1.5;

/// Space for a duration (whole notes), before the density factor: the table, linear in
/// log2(d) between its points, sqrt(2) per doubling above the whole note (Dorico).
pub fn duration_space(d: f64) -> f32 {
    if d.is_nan() || d <= 0.0 {
        return SPACE_FLOOR;
    }
    let l = d.log2();
    let (first, last) = (TABLE[0], TABLE[TABLE.len() - 1]);
    if d <= first.0 {
        let below = (first.0.log2() - l) as f32;
        return (first.1 - SPACE_PER_HALVING_BELOW * below).max(SPACE_FLOOR);
    }
    if d >= last.0 {
        return last.1 * 2f32.powf(((l - last.0.log2()) / 2.0) as f32);
    }
    for w in TABLE.windows(2) {
        let (a, b) = (w[0], w[1]);
        if d <= b.0 {
            let t = ((l - a.0.log2()) / (b.0.log2() - a.0.log2())) as f32;
            return a.1 + t * (b.1 - a.1);
        }
    }
    last.1
}

/// Below this force a line no longer fits with its springs at their rods: the springs move
/// from where they stand at this force to their [`Spring::hard`] lengths, which they reach at
/// [`HARD_FORCE`]. Far below any force a line that fits at its rods needs, so such a line is
/// not affected.
pub const GIVE_FORCE: f32 = -1.0e3;
/// The force at which every spring stands at its hard length: an overfull line's.
pub const HARD_FORCE: f32 = -1.0e4;

/// One spring: ideal length, minimum length (rod), and its flexibility per unit force when
/// the line is stretched (`flex`) and when it is compressed (`squeeze`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub ideal: f32,
    pub min: f32,
    pub flex: f32,
    pub squeeze: f32,
    /// Its length where the line fits no other way ([`GIVE_FORCE`]): the measure's lengths at
    /// the rods without [`DOT_NEXT_MIN`] ([`give_way`]); `None`: its floor, as at its rods.
    pub hard: Option<f32>,
}

impl Spring {
    pub fn len(&self, force: f32) -> f32 {
        if force < GIVE_FORCE {
            let at = self.soft_len(GIVE_FORCE);
            return at - (at - self.hard_len()) * give_share(force);
        }
        self.soft_len(force)
    }

    /// Its length above [`GIVE_FORCE`].
    fn soft_len(&self, force: f32) -> f32 {
        let k = if force < 0.0 { self.squeeze } else { self.flex };
        (self.ideal + force * k).max(self.min)
    }

    /// Its length at [`HARD_FORCE`].
    fn hard_len(&self) -> f32 {
        self.hard.unwrap_or_else(|| self.floor())
    }

    /// The length it never goes below: its rod, or its ideal when it cannot be compressed.
    fn floor(&self) -> f32 {
        if self.squeeze > 1e-6 {
            self.min
        } else {
            self.min.max(self.ideal)
        }
    }
}

/// How far a force below [`GIVE_FORCE`] has moved the springs towards their hard lengths: 0 at
/// [`GIVE_FORCE`], 1 at [`HARD_FORCE`] and below.
fn give_share(force: f32) -> f32 {
    ((GIVE_FORCE - force) / (GIVE_FORCE - HARD_FORCE)).clamp(0.0, 1.0)
}

/// The width of a chain of springs as a function of the force, for fast evaluation: springs
/// sorted by the force at which they leave their minimum, with prefix sums.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpaceForce {
    /// Force at which each flexible spring leaves its rod, ascending.
    release: Vec<f32>,
    /// Prefix sums over that order (length n + 1).
    p_ideal: Vec<f32>,
    p_flex: Vec<f32>,
    p_squeeze: Vec<f32>,
    p_min: Vec<f32>,
    /// Width of the rigid springs.
    rigid: f32,
    /// Width at [`GIVE_FORCE`] and at [`HARD_FORCE`] (every spring at its hard length).
    at_give: f32,
    hard: f32,
}

impl SpaceForce {
    pub fn new(springs: &[Spring]) -> SpaceForce {
        let mut flexible: Vec<(f32, Spring)> = Vec::new();
        let mut rigid = 0.0;
        for s in springs {
            // Below its ideal a spring leaves its rod at a negative force (by `squeeze`); one
            // whose rod is above its ideal leaves it at a positive force (by `flex`).
            let floor = s.floor();
            if floor < s.ideal {
                flexible.push(((floor - s.ideal) / s.squeeze, *s));
            } else if s.flex > 1e-6 {
                flexible.push(((floor - s.ideal) / s.flex, *s));
            } else {
                rigid += floor;
            }
        }
        flexible.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at_give = springs.iter().map(|s| s.soft_len(GIVE_FORCE)).sum();
        let hard = springs.iter().map(Spring::hard_len).sum();
        let mut out = SpaceForce { rigid, at_give, hard, ..Default::default() };
        let (mut i, mut f, mut q, mut m) = (0.0, 0.0, 0.0, 0.0);
        out.p_ideal.push(0.0);
        out.p_flex.push(0.0);
        out.p_squeeze.push(0.0);
        out.p_min.push(0.0);
        for (r, s) in flexible {
            out.release.push(r);
            i += s.ideal;
            f += s.flex;
            q += s.squeeze;
            m += s.floor();
            out.p_ideal.push(i);
            out.p_flex.push(f);
            out.p_squeeze.push(q);
            out.p_min.push(m);
        }
        out
    }

    /// Total width at a force.
    pub fn width(&self, force: f32) -> f32 {
        if force < GIVE_FORCE {
            return self.at_give - (self.at_give - self.hard) * give_share(force);
        }
        let k = self.release.partition_point(|&r| r <= force);
        let n = self.release.len();
        self.rigid + self.p_ideal[k] + force * self.slope_of(k, force) + (self.p_min[n] - self.p_min[k])
    }

    /// Flexibility of the first `k` springs in release order: below force 0 only springs that
    /// are being compressed have left their rods.
    fn slope_of(&self, k: usize, force: f32) -> f32 {
        if force < 0.0 {
            self.p_squeeze[k]
        } else {
            self.p_flex[k]
        }
    }

    /// Width with every spring at its hard length ([`HARD_FORCE`]).
    pub fn min_width(&self) -> f32 {
        self.hard
    }

    /// Sum of the flexibilities of the springs that are not at their rods at this force; below
    /// [`GIVE_FORCE`] how fast the width falls towards its hard width.
    pub fn slope(&self, force: f32) -> f32 {
        if force < GIVE_FORCE {
            return if force > HARD_FORCE { (self.at_give - self.hard) / (GIVE_FORCE - HARD_FORCE) } else { 0.0 };
        }
        let k = self.release.partition_point(|&r| r <= force);
        self.slope_of(k, force)
    }

    /// Force at which every flexible spring has left its rod (the width is linear above it).
    pub fn last_release(&self) -> f32 {
        self.release.last().copied().unwrap_or(f32::NEG_INFINITY)
    }
}

/// The spacing of one measure's body (from the end of whatever precedes its first column to
/// the start of what follows its last: a bar line or a clef change).
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureSpacing {
    /// `springs[0]`: body start to column 0; `springs[i]`: column i-1 to column i; the last:
    /// last column to the body end. A measure without columns has one spring.
    pub springs: Vec<Spring>,
    pub force: SpaceForce,
    /// Width of the bar line at the measure's end.
    pub bar_width: f32,
    /// The same where the measure ends a line ([`line_end_bar_width`]).
    pub line_end_bar_width: f32,
}

impl MeasureSpacing {
    /// Body width at a force.
    pub fn width(&self, force: f32) -> f32 {
        self.force.width(force)
    }

    /// Natural width (force 0).
    pub fn natural(&self) -> f32 {
        self.force.width(0.0)
    }

    /// x of every column from the body start at a force, then the body end.
    pub fn positions(&self, force: f32) -> Vec<f32> {
        let mut x = 0.0;
        let mut out = Vec::with_capacity(self.springs.len());
        for s in &self.springs {
            x += s.len(force);
            out.push(x);
        }
        out
    }
}

/// A spring before its flexibility is known.
#[derive(Debug, Clone, Copy)]
struct Draft {
    ideal: f32,
    min: f32,
    /// The ideal from the durations alone (plus displaced heads).
    base: f32,
    /// Ink inside the ideal that does not stretch (heads).
    rigid: f32,
    /// After an augmentation dot: all ink inside the gap on the dotted staves (head, dot, the
    /// next column's accidentals; their rod less its pad). What is left of the ideal is the
    /// white that compression takes.
    dotted: Option<f32>,
    /// A flexibility that does not follow from the ideal.
    flex: Option<f32>,
    /// Time step and ruling duration: gaps with equal keys are equal in rhythm.
    key: Option<(f64, f64)>,
}

impl Draft {
    fn spring(&self) -> Spring {
        let flex = self.flex.unwrap_or_else(|| (self.ideal - self.rigid).max(0.25 * self.ideal));
        // After a dot a compressed gap gives up its white only: the dot and the signs of the
        // next column nearly fill it, and it must not fall to its rod while its neighbours
        // still have room.
        let squeeze = match self.dotted {
            Some(ink) => (self.ideal - self.rigid.max(ink)).clamp(0.0, flex),
            None => flex,
        };
        Spring { ideal: self.ideal.max(self.min), min: self.min, flex, squeeze, hard: None }
    }
}

/// Springs and rods of one measure. `density` multiplies the duration table.
pub fn measure_spacing(cols: &MeasureColumns, measure: &ir::Measure, font: &Font, density: f32) -> MeasureSpacing {
    measure_spacing_before(cols, measure, None, font, density)
}

/// [`measure_spacing`] that also knows the next measure (its columns and events), so a hairpin
/// running into the next measure's first note gets its room before the bar line.
pub fn measure_spacing_before(
    cols: &MeasureColumns,
    measure: &ir::Measure,
    next: Option<(&MeasureColumns, &ir::Measure)>,
    font: &Font,
    density: f32,
) -> MeasureSpacing {
    measure_spacing_with(cols, measure, next, font, density, DotRules::Both)
}

/// Which of the two rules for the gap after an augmentation dot a measure's spacing keeps: the
/// white of [`DOT_NEXT_MIN`] before the next ink, and a compressed gap giving up white only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotRules {
    Both,
    /// Without [`DOT_NEXT_MIN`]: the lengths a bar too wide for its line gives way to
    /// ([`give_way`]).
    WhiteOnly,
    /// [`DOT_NEXT_MIN`] before an accidental only, and no white-only squeeze: the spacing a
    /// breaking that saves a page gives way to (`paged_systems` in `layout/mod.rs`). A dot
    /// nearer a sign reads with it (`G.#A`), so that white stays; nearer a head or a rest it
    /// still reads as the dot of the note before.
    Signs,
    /// Neither: the lengths a bar too wide for its line gives way to in the spacing of
    /// [`DotRules::Signs`].
    Neither,
}

/// [`measure_spacing_before`] with the given rules after a dot ([`DotRules`]).
pub fn measure_spacing_with(
    cols: &MeasureColumns,
    measure: &ir::Measure,
    next: Option<(&MeasureColumns, &ir::Measure)>,
    font: &Font,
    density: f32,
    rules: DotRules,
) -> MeasureSpacing {
    let density = if density > 0.0 { density } else { 1.0 };
    let bar_width = bar_width(measure.bar_end, font);
    let line_end_bar_width = line_end_bar_width(measure.bar_end, font);
    let space = |d: f64| duration_space(d) * density;
    let c = &cols.columns;
    let rest_need = cols
        .measure_rests
        .iter()
        .map(|r| r.width + 2.0 * MEASURE_REST_PAD)
        .fold(0.0f32, f32::max);

    if c.is_empty() {
        let ideal = (space(cols.length) + FULL_MEASURE_EXTRA).max(rest_need);
        let min = rest_need.max(2.0);
        let flex = (ideal * 0.75).max(0.1);
        let springs = vec![Spring { ideal, min, flex, squeeze: flex, hard: None }];
        return MeasureSpacing { force: SpaceForce::new(&springs), springs, bar_width, line_end_bar_width };
    }

    let staves = cols.staves;
    let left_ext = |i: usize| -> f32 {
        c[i].extents.iter().filter(|e| e.used).map(|e| -e.left).fold(0.0f32, f32::max)
    };
    let right_ext = |i: usize| -> f32 { c[i].extents.iter().filter(|e| e.used).map(|e| e.right).fold(0.0f32, f32::max) };
    let head_w = |i: usize| -> f32 {
        c[i].notes
            .iter()
            .flat_map(|n| n.heads.iter().map(|h| h.width))
            .fold(0.0f32, f32::max)
            .max(1.0)
    };
    // Heads on the far side of a stem make a chord wider than one head: that width is part
    // of the note, not white space, so it adds to the ideal (right of the left column, left
    // of the right one).
    let displaced_right = |i: usize| -> f32 {
        let normal = c[i].notes.iter().flat_map(|n| n.heads.iter().filter(|h| !h.displaced).map(|h| h.x + h.width));
        let all = c[i].notes.iter().flat_map(|n| n.heads.iter().map(|h| h.x + h.width));
        (all.fold(0.0f32, f32::max) - normal.fold(0.0f32, f32::max)).max(0.0)
    };
    let displaced_left = |i: usize| -> f32 {
        c[i].notes.iter().flat_map(|n| n.heads.iter().map(|h| -h.x)).fold(0.0f32, f32::max)
    };
    // A clef change before a column: extra white on its staff in the rod, and its width plus
    // its gap to the note on top of the rhythmic space (it is not part of the note's time, so
    // it adds room rather than taking the note's).
    let clef_pad = |i: usize, s: usize| -> f32 {
        if c[i].clefs.iter().any(|k| k.staff == s) {
            CLEF_BEFORE - COLUMN_PAD
        } else {
            0.0
        }
    };
    let clef_block = |i: usize| -> f32 {
        c[i].clefs
            .iter()
            .map(|k| k.bounds.x1 - k.bounds.x0 + super::columns::CLEF_NOTE_GAP)
            .fold(0.0f32, f32::max)
    };
    // Least distance between columns `j` and `i` on staff `s`: their ink plus [`COLUMN_PAD`],
    // and [`DOT_NEXT_MIN`] after an augmentation dot (before the next accidental only, with
    // [`DotRules::Signs`]).
    let staff_rod = |j: usize, i: usize, s: usize| -> f32 {
        let left = c[i].extents[s].left;
        let ink = c[j].extents[s].right - left + COLUMN_PAD;
        let next = match rules {
            DotRules::Both => Some(left),
            DotRules::Signs => sign_left(&c[i], s),
            DotRules::WhiteOnly | DotRules::Neither => None,
        };
        let dot = dot_right(&c[j], s, font).zip(next).map_or(0.0, |(d, l)| d - l + DOT_NEXT_MIN);
        ink.max(dot) + clef_pad(i, s)
    };
    let ruling = |i: usize, dt: f64| -> f64 { c[i].shortest.filter(|&d| d > 0.0).unwrap_or(dt) };
    let duration_gap = |i: usize, dt: f64| -> f32 {
        if dt <= 0.0 {
            return 0.0;
        }
        let d = ruling(i, dt);
        space(d) * (dt / d) as f32
    };

    let mut drafts: Vec<Draft> = Vec::with_capacity(c.len() + 1);
    // Body start to the first column.
    {
        let l = left_ink(&c[0], font);
        let min = BAR_NOTE_MIN.max(l + BAR_ACCIDENTAL_MIN);
        let ideal = BAR_NOTE.max(l + BAR_ACCIDENTAL) + BAR_STEM_CORRECTION * bar_stem(&c[0], staves, Dir::Down);
        drafts.push(Draft { ideal, min, base: ideal, rigid: 0.0, dotted: None, flex: Some(BAR_NOTE_FLEX), key: None });
    }
    for i in 1..c.len() {
        let rod = (0..staves)
            .filter(|&s| c[i - 1].extents[s].used && c[i].extents[s].used)
            .map(|s| staff_rod(i - 1, i, s))
            .fold(0.0f32, f32::max);
        if c[i - 1].grace > 0 {
            let pad = if c[i].grace > 0 { GRACE_PAD } else { GRACE_MAIN_PAD };
            let min = rod.max(right_ext(i - 1) + left_ext(i) + pad * 0.5);
            let ideal = min.max(rod + pad - COLUMN_PAD);
            drafts.push(Draft { ideal, min, base: ideal, rigid: ideal, dotted: None, flex: Some(0.0), key: None });
            continue;
        }
        let dt = c[i].time - c[i - 1].time;
        let disp = displaced_right(i - 1) + displaced_left(i);
        let clef = clef_block(i);
        let base = duration_gap(i - 1, dt) + disp + clef;
        let dotted = (0..staves)
            .filter(|_| matches!(rules, DotRules::Both | DotRules::WhiteOnly))
            .filter(|&s| c[i - 1].extents[s].used && c[i].extents[s].used && dot_right(&c[i - 1], s, font).is_some())
            .map(|s| staff_rod(i - 1, i, s) - COLUMN_PAD)
            .reduce(f32::max);
        drafts.push(Draft {
            ideal: base.max(rod + BREATH),
            min: rod,
            base,
            rigid: head_w(i - 1) + disp + clef,
            dotted,
            flex: None,
            // A gap widened by a clef is not one of a run of equal gaps.
            key: (clef == 0.0).then_some((dt, ruling(i - 1, dt))),
        });
    }
    // Last column to the body end.
    {
        let k = c.len() - 1;
        let dt = cols.length - c[k].time;
        let mut ideal = duration_gap(k, dt) - NOTE_BAR_REDUCE;
        if c.iter().filter(|x| x.grace == 0).count() == 1 {
            ideal += FULL_MEASURE_EXTRA;
        }
        let r = right_ext(k);
        let min = r + NOTE_BAR_MIN;
        let ideal = (ideal + displaced_right(k)).max(r + NOTE_BAR_MIN + BREATH)
            + BAR_STEM_CORRECTION * bar_stem(&c[k], staves, Dir::Up);
        drafts.push(Draft { ideal, min, base: ideal, rigid: head_w(k), dotted: None, flex: None, key: None });
    }

    even_runs(&mut drafts);

    // Optical corrections between columns, after evening (they are meant to be uneven).
    for i in 1..c.len() {
        if c[i - 1].grace > 0 || c[i].grace > 0 {
            continue;
        }
        let corr = stem_correction(&c[i - 1], &c[i], staves);
        if corr != 0.0 {
            let d = &mut drafts[i];
            let floor = (d.min + BREATH).min(d.ideal);
            d.ideal = (d.ideal + corr).max(floor);
        }
    }

    let mut springs: Vec<Spring> = drafts.iter().map(Draft::spring).collect();

    // Rods over several springs: a staff that has nothing in the columns between.
    for s in 0..staves {
        let mut last: Option<usize> = None;
        for i in 0..c.len() {
            if !c[i].extents[s].used {
                continue;
            }
            if let Some(j) = last {
                if j + 1 < i {
                    spread_rod(&mut springs[j + 1..=i], staff_rod(j, i, s));
                }
            }
            last = Some(i);
        }
        // Its last column to the bar line, when the columns after it hold other staves only:
        // its right extent keeps the bar line's distance as the last column's does.
        if let Some(j) = last.filter(|&j| j + 1 < c.len()) {
            spread_rod(&mut springs[j + 1..], c[j].extents[s].right + NOTE_BAR_MIN);
        }
    }

    // Whole-bar rests next to notes on other staves.
    spread_rod(&mut springs, rest_need);

    // Hairpins: room between the columns of their ends; one that runs into the next measure's
    // first note takes the room before the bar line, less what the bar line and the next
    // measure's lead-in give it at any force (its least length).
    let end = springs.len() - 1;
    for (i, j, need) in hairpin_rods(cols, measure, next, font) {
        match j {
            Some(j) => spread_rod(&mut springs[i + 1..=j], need),
            None => {
                let lead_in = bar_width + BAR_NOTE_MIN;
                spread_rod(&mut springs[i + 1..=end], need - lead_in);
            }
        }
    }

    MeasureSpacing { force: SpaceForce::new(&springs), springs, bar_width, line_end_bar_width }
}

/// Rods for hairpins: (first column, last column or `None` for the next measure's first
/// column, least distance between the notes' left edges). A hairpin runs from a note with
/// `\<` or `\>` to the next note of its voice with `\!` or a dynamic, inside the measure or
/// on the next measure's first note; it needs [`HAIRPIN_ROOM`] plus half of the dynamic at each
/// end between the notes' centres.
fn hairpin_rods(
    cols: &MeasureColumns,
    measure: &ir::Measure,
    next: Option<(&MeasureColumns, &ir::Measure)>,
    font: &Font,
) -> Vec<(usize, Option<usize>, f32)> {
    let column_of = |c: &MeasureColumns, voice: usize, event: usize| -> Option<usize> {
        c.columns.iter().position(|c| c.grace == 0 && c.notes.iter().any(|n| n.voice == voice && n.event == event))
    };
    let head_half = |c: &MeasureColumns, col: usize| -> f32 {
        c.columns[col].notes.iter().flat_map(|n| n.heads.iter().map(|h| h.width)).fold(0.0f32, f32::max) / 2.0
    };
    let half_dynamic = |e: &ir::Event| -> f32 {
        e.marks
            .iter()
            .find_map(|m| match m {
                ir::Mark::Dynamic(d) => super::marks::dynamic_glyph(d)
                    .map(|g| {
                        let b = bbox(font, g, 1.0);
                        (b.x1 - b.x0) / 2.0
                    })
                    .or_else(|| super::marks::letter_dynamic_width(font, d).map(|w| w / 2.0)),
                _ => None,
            })
            .unwrap_or(0.0)
    };
    let ends = |x: &ir::Event| x.grace.is_none() && x.marks.iter().any(|m| matches!(m, ir::Mark::HairpinEnd | ir::Mark::Dynamic(_)));
    let mut out = Vec::new();
    for (vi, vm) in measure.voices.iter().enumerate() {
        for (k, e) in vm.events.iter().enumerate() {
            if e.grace.is_some() || !e.marks.iter().any(|m| matches!(m, ir::Mark::HairpinStart { .. })) {
                continue;
            }
            let Some(i) = column_of(cols, vi, k) else { continue };
            let start = half_dynamic(e) + head_half(cols, i);
            if let Some((l, last)) = vm.events.iter().enumerate().skip(k + 1).find(|(_, x)| ends(x)) {
                if let Some(j) = column_of(cols, vi, l).filter(|&j| j > i) {
                    out.push((i, Some(j), start + HAIRPIN_ROOM + half_dynamic(last) - head_half(cols, j)));
                }
                continue;
            }
            // Into the next measure: its first main event of the same voice, at its first column.
            let Some((nc, nm)) = next else { continue };
            let Some(nvi) = nm.voices.iter().position(|v| v.voice == vm.voice) else { continue };
            let Some((l, last)) = nm.voices[nvi].events.iter().enumerate().find(|(_, x)| x.grace.is_none()) else { continue };
            if ends(last) && column_of(nc, nvi, l) == nc.columns.iter().position(|c| c.grace == 0) {
                if let Some(j) = column_of(nc, nvi, l) {
                    out.push((i, None, start + HAIRPIN_ROOM + half_dynamic(last) - head_half(nc, j)));
                }
            }
        }
    }
    out
}

/// Width of a chain of springs at a force.
fn chain_len(springs: &[Spring], force: f32) -> f32 {
    springs.iter().map(|s| s.len(force)).sum()
}

/// The force at which the chain is `target` long; `None` when it is at least that long at
/// any force (its rods alone reach it) or cannot stretch at all.
fn force_reaching(springs: &[Spring], target: f32) -> Option<f32> {
    const FAR: f32 = 1e4;
    if chain_len(springs, -FAR) >= target - 1e-5 || chain_len(springs, FAR) < target {
        return None;
    }
    let (mut lo, mut hi) = (-FAR, FAR);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if chain_len(springs, mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-5 {
            break;
        }
    }
    Some(hi)
}

/// Extra rods between columns `(a, b, least distance)`, e.g. [`super::marks::lane_rods`]:
/// room for rows of dynamics and texts. `b` equal to the number of columns is the body's end
/// (as in [`MeasureSpacing::positions`]). At natural width each rod keeps [`BREATH`] of air.
pub fn add_rods(sp: &mut MeasureSpacing, rods: &[(usize, usize, f32)]) {
    add_rods_with(sp, rods, BREATH);
}

/// [`add_rods`] with the air a rod keeps at natural width: 0 for rods whose least distance
/// already holds the white they need (syllables keep their word gap:
/// [`super::lyrics::ROD_BREATH`]).
pub fn add_rods_with(sp: &mut MeasureSpacing, rods: &[(usize, usize, f32)], breath: f32) {
    if rods.is_empty() {
        return;
    }
    for &(a, b, need) in rods {
        if a < b && b < sp.springs.len() {
            spread_rod_with(&mut sp.springs[a + 1..=b], need, breath);
        }
    }
    sp.force = SpaceForce::new(&sp.springs);
}

/// Rods to the body's edges, which [`add_rods`] cannot address (e.g.
/// [`super::marks::edge_rods`]): `starts` `(b, d)` keeps column `b` at least `d` after the body
/// start; `ends` `(a, d)` keeps the body end at least `d` after column `a` (`None`: after the
/// body start). `breath` as for [`add_rods_with`].
pub fn add_edge_rods(sp: &mut MeasureSpacing, starts: &[(usize, f32)], ends: &[(Option<usize>, f32)], breath: f32) {
    if starts.is_empty() && ends.is_empty() {
        return;
    }
    let n = sp.springs.len();
    for &(b, need) in starts {
        if b + 1 < n {
            spread_rod_with(&mut sp.springs[..=b], need, breath);
        }
    }
    for &(a, need) in ends {
        let from = a.map_or(0, |a| a + 1);
        if from < n {
            spread_rod_with(&mut sp.springs[from..], need, breath);
        }
    }
    sp.force = SpaceForce::new(&sp.springs);
}

/// Whether a measure's columns hold an augmentation dot: only then do its rods differ without
/// [`DOT_NEXT_MIN`].
pub fn has_dots(cols: &MeasureColumns) -> bool {
    cols.columns.iter().any(|c| c.notes.iter().any(|n| !n.dots.is_empty()))
}

/// Lets the rods of `sp` that keep [`DOT_NEXT_MIN`] after a dot give way where the line fits
/// no other way: `hard` is the same measure's spacing without them (every other rod the
/// same), and below [`GIVE_FORCE`] each spring moves to its length there ([`Spring::hard`]).
/// Every rod of `hard` holds all the way, since both ends of the move meet it. Nothing changes
/// where `hard` is no narrower.
pub fn give_way(sp: &mut MeasureSpacing, hard: &MeasureSpacing) {
    if hard.springs.len() != sp.springs.len() || hard.force.min_width() >= sp.force.min_width() - 1e-4 {
        return;
    }
    for (s, h) in sp.springs.iter_mut().zip(&hard.springs) {
        s.hard = Some(h.floor());
    }
    sp.force = SpaceForce::new(&sp.springs);
}

/// Makes a chain of springs at least `need` long at every force and at least
/// `need + BREATH` at its natural length: every spring gets the length it has at the force
/// where the chain reaches that width, so the extra space spreads over the chain in
/// proportion to the flexibilities instead of landing in one gap. A chain that cannot
/// stretch puts the rest on its last spring.
fn spread_rod(springs: &mut [Spring], need: f32) {
    spread_rod_with(springs, need, BREATH);
}

/// [`spread_rod`] with `breath` in place of [`BREATH`].
fn spread_rod_with(springs: &mut [Spring], need: f32, breath: f32) {
    if springs.is_empty() || need <= 0.0 {
        return;
    }
    let min_sum: f32 = springs.iter().map(|s| s.min).sum();
    if min_sum < need {
        match force_reaching(springs, need) {
            Some(f) => {
                for s in springs.iter_mut() {
                    s.min = s.min.max(s.len(f));
                    s.ideal = s.ideal.max(s.min);
                }
            }
            None => {
                let s = springs.last_mut().expect("not empty");
                s.min += need - min_sum;
                s.ideal = s.ideal.max(s.min);
            }
        }
    }
    let natural: f32 = springs.iter().map(|s| s.ideal.max(s.min)).sum();
    if natural < need + breath {
        match force_reaching(springs, need + breath) {
            Some(f) => {
                for s in springs.iter_mut() {
                    s.ideal = s.ideal.max(s.len(f));
                }
            }
            None => {
                let s = springs.last_mut().expect("not empty");
                s.ideal += need + breath - natural;
            }
        }
    }
}

/// Evens out runs of rhythmically equal gaps (see the module notes): inside each run in
/// which at least a quarter of the gaps were widened by their rods, the run's total length
/// is shared out equally, every gap keeping at least its rod plus [`EVEN_BREATH`] and its
/// duration space; when those floors hold at least a third of the gaps above the shared
/// length, the others rise to the lowest such floor (the run grows).
fn even_runs(d: &mut [Draft]) {
    let same = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    let end = d.len().saturating_sub(1);
    let mut k = 1;
    while k < end {
        let Some(key) = d[k].key else {
            k += 1;
            continue;
        };
        let mut e = k + 1;
        while e < end && d[e].key.is_some_and(|x| same(x, key)) {
            e += 1;
        }
        level(&mut d[k..e]);
        k = e;
    }
}

fn level(run: &mut [Draft]) {
    let n = run.len();
    let widened = run.iter().filter(|s| s.ideal > s.base + 1e-3).count();
    if n < 3 || widened == 0 || widened * 4 < n {
        return;
    }
    let total: f32 = run.iter().map(|s| s.ideal).sum();
    let floor = |s: &Draft| (s.min + EVEN_BREATH).max(s.base).min(s.ideal);
    // Water level: gaps whose floor is above it keep their floor, the others share the rest.
    let mut fixed = vec![false; n];
    loop {
        let (mut rest, mut free) = (total, 0usize);
        for (s, &f) in run.iter().zip(&fixed) {
            if f {
                rest -= floor(s);
            } else {
                free += 1;
            }
        }
        if free == 0 {
            return;
        }
        let lambda = rest / free as f32;
        let mut changed = false;
        for (s, f) in run.iter().zip(fixed.iter_mut()) {
            if !*f && floor(s) > lambda {
                *f = true;
                changed = true;
            }
        }
        if !changed {
            // Gaps held up by their rods: when they are at least a third of the run, the
            // others rise to the lowest of them.
            let held = fixed.iter().filter(|&&f| f).count();
            let lowest = run.iter().zip(&fixed).filter(|(_, &f)| f).map(|(s, _)| floor(s)).fold(f32::INFINITY, f32::min);
            let level = if held * 3 >= n && lowest.is_finite() { lambda.max(lowest) } else { lambda };
            for (s, &f) in run.iter_mut().zip(&fixed) {
                s.ideal = if f { floor(s) } else { level };
            }
            return;
        }
    }
}

/// Right edge of the augmentation dots of a column on one staff.
fn dot_right(col: &Column, staff: usize, font: &Font) -> Option<f32> {
    col.notes
        .iter()
        .filter(|n| n.staff == staff)
        .flat_map(|n| n.dots.iter().map(|d| d.x + bbox(font, AUGMENTATION_DOT, n.scale).x1))
        .reduce(f32::max)
}

/// Left edge of the accidentals of a column on one staff.
fn sign_left(col: &Column, staff: usize) -> Option<f32> {
    col.notes.iter().filter(|n| n.staff == staff).flat_map(|n| n.accidentals.iter().map(|a| a.bounds.x0)).reduce(f32::min)
}

/// How far the ink of a column reaches left of its x on any staff, without its ledger lines:
/// heads (on the left of a stem), accidentals, rests, arpeggios and clefs; what keeps
/// [`BAR_ACCIDENTAL`] from a bar line.
fn left_ink(col: &Column, font: &Font) -> f32 {
    let mut l = 0.0f32;
    for n in &col.notes {
        for b in n.glyph_head_boxes(font) {
            l = l.max(-b.x0);
        }
        for a in &n.accidentals {
            l = l.max(-a.bounds.x0);
        }
        if let Some(r) = &n.rest {
            l = l.max(-(bbox(font, r.glyph, n.scale).x0 + r.x));
        }
    }
    for a in &col.arpeggios {
        l = l.max(-a.bounds().x0);
    }
    for tie in &col.half_ties {
        l = l.max(-tie.x0);
    }
    for k in &col.clefs {
        l = l.max(-k.bounds.x0);
    }
    l
}

/// The one chord with a stem on `staff` in a column, when there is exactly one chord there
/// (several voices on a staff get no optical correction).
fn lone_stem(col: &Column, staff: usize) -> Option<&NoteLayout> {
    let mut it = col.notes.iter().filter(|n| n.staff == staff && !n.heads.is_empty());
    let n = it.next()?;
    if it.next().is_some() {
        return None;
    }
    n.stem.as_ref()?;
    Some(n)
}

/// Vertical extent of a stem (staff y).
fn stem_span(n: &NoteLayout) -> (f32, f32) {
    n.stem.map_or((0.0, 0.0), |s| (s.base_y.min(s.tip_y), s.base_y.max(s.tip_y)))
}

fn shared(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

fn stem_length(n: &NoteLayout) -> f32 {
    let (y0, y1) = stem_span(n);
    y1 - y0
}

/// Optical correction of the gap between two columns, averaged over the staves where both
/// columns hold one stemmed chord. With the heads `d` apart, two stems on opposite sides of
/// their heads stand `d + dx` apart, `dx` being the difference of the stems' places in their
/// columns. Where the stems stand beside each other the eye reads `d + w * dx`, `w` being
/// [`STEM_WEIGHT`] times the share of the longer stem that has the other beside it, so the
/// gap takes `-w * dx`. A flag between the stems (an up stem's, before a down stem) fills
/// their white: no correction.
fn stem_correction(l: &Column, r: &Column, staves: usize) -> f32 {
    let (mut sum, mut count) = (0.0f32, 0usize);
    for s in 0..staves {
        let (Some(a), Some(b)) = (lone_stem(l, s), lone_stem(r, s)) else { continue };
        count += 1;
        let (Some(sa), Some(sb)) = (a.stem, b.stem) else { continue };
        let longer = stem_length(a).max(stem_length(b));
        if sa.dir == sb.dir || longer <= 0.0 || (sa.dir == Dir::Up && a.flag.is_some()) {
            continue;
        }
        let beside = shared(stem_span(a), stem_span(b)) / longer;
        sum -= STEM_WEIGHT * beside * (sb.x - sa.x);
    }
    if count == 0 {
        0.0
    } else {
        sum / count as f32
    }
}

/// Share of the bar line that an unflagged stem in direction `dir` stands beside, the largest
/// over the staves.
fn bar_stem(col: &Column, staves: usize, dir: Dir) -> f32 {
    (0..staves)
        .filter_map(|s| lone_stem(col, s))
        .filter(|n| n.flag.is_none() && n.stem.is_some_and(|st| st.dir == dir))
        .map(|n| shared(stem_span(n), (0.0, BAR_LINE_LENGTH)) / BAR_LINE_LENGTH)
        .fold(0.0f32, f32::max)
}

// ------------------------------------------------------------------------------------------
// Bar lines
// ------------------------------------------------------------------------------------------

/// The pieces of a bar line, left to right: (kind, x of its left edge, width).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BarPiece {
    Thin,
    Thick,
    Dots,
}

/// Pieces of a bar line with x offsets from its left edge, and its total width. Thicknesses
/// and separations are the font's engraving defaults.
pub fn bar_pieces(kind: BarLine, font: &Font) -> (Vec<(BarPiece, f32, f32)>, f32) {
    let d = font.defaults();
    let thin = d.thin_barline_thickness;
    let thick = d.thick_barline_thickness;
    let dot_w = bbox(font, REPEAT_DOT, 1.0).x1;
    use BarPiece::*;
    let seq: Vec<(BarPiece, f32)> = match kind {
        BarLine::Single => vec![(Thin, 0.0)],
        BarLine::Double => vec![(Thin, 0.0), (Thin, d.barline_separation)],
        BarLine::Final => vec![(Thin, 0.0), (Thick, d.thin_thick_barline_separation)],
        BarLine::RepeatEnd => vec![
            (Dots, 0.0),
            (Thin, d.repeat_barline_dot_separation),
            (Thick, d.thin_thick_barline_separation),
        ],
        BarLine::RepeatStart => vec![
            (Thick, 0.0),
            (Thin, d.thin_thick_barline_separation),
            (Dots, d.repeat_barline_dot_separation),
        ],
        BarLine::RepeatBoth => vec![
            (Dots, 0.0),
            (Thin, d.repeat_barline_dot_separation),
            (Thick, d.thin_thick_barline_separation),
            (Thin, d.thin_thick_barline_separation),
            (Dots, d.repeat_barline_dot_separation),
        ],
    };
    let mut x = 0.0;
    let mut out = Vec::with_capacity(seq.len());
    for (p, gap) in seq {
        x += gap;
        let w = match p {
            Thin => thin,
            Thick => thick,
            Dots => dot_w,
        };
        out.push((p, x, w));
        x += w;
    }
    (out, x)
}

/// Width of a bar line.
pub fn bar_width(kind: BarLine, font: &Font) -> f32 {
    bar_pieces(kind, font).1
}

/// Width of a bar line where it ends a line ([`BarLine::line_end`]).
pub fn line_end_bar_width(kind: BarLine, font: &Font) -> f32 {
    bar_width(kind.line_end(), font)
}

// ------------------------------------------------------------------------------------------
// Prefatory items
// ------------------------------------------------------------------------------------------

/// Prefatory gaps, glyph box to glyph box: narrow, so clef, key and time signature read as one
/// group, and wide enough that each reads alone. [`CLEF_KEY`], [`KEY_TIME`], [`CLEF_TIME`],
/// [`CANCEL_KEY`], [`CLEF_BAR`], [`CLEF_REPEAT`], [`KEY_REPEAT`], [`TIME_REPEAT`] and
/// [`COURTESY_TAIL`] are LilyPond's default distances between these items (the `space-alist`
/// values of its clef, key signature, time signature and cancellation). Line start: left edge
/// of the staff to the clef.
pub const CLEF_LEFT: f32 = 0.75;
/// Clef to key signature.
pub const CLEF_KEY: f32 = 0.82;
/// Key signature to time signature.
pub const KEY_TIME: f32 = 1.15;
/// Clef to time signature without a key.
pub const CLEF_TIME: f32 = 1.52;
/// Between the accidentals of a key signature, box to box: touching at most, never overlapping,
/// so the signature stays compact (seven sharps 7.7 sp wide).
pub const KEY_ACC_GAP: f32 = 0.0;
/// Cancellation naturals to the new key signature.
pub const CANCEL_KEY: f32 = 0.5;
/// Extra space after a header or a change beyond the bar-to-note spring ([`BAR_NOTE`]), so the
/// first note stands clear of the header: from a time signature to a plain note 2.0 in all,
/// from a key signature or a clef 2.45. An accidental on the first note does not reach into
/// this space (the header width does not know the first column).
pub const HEADER_TAIL: f32 = 1.55;
pub const HEADER_TAIL_TIME: f32 = 1.1;
/// The same after a key or time change inside a line: key signature to a plain note 2.55,
/// time signature 1.85 (m1 key-all, key-cancel-naturals, meter-all).
pub const CHANGE_TAIL: f32 = 1.65;
pub const CHANGE_TAIL_TIME: f32 = 0.95;
/// Bar line to a key or time change after it.
pub const BAR_CHANGE: f32 = 0.9;
/// Note to a clef change, and the clef change to its bar line.
pub const NOTE_CLEF: f32 = 0.3;
pub const CLEF_BAR: f32 = 0.7;
/// After courtesy items at a line end, to the end of the staff lines.
pub const COURTESY_TAIL: f32 = 0.5;
/// A repeat that starts a line: its `.|:` follows the clef, key and time signature (from the
/// widest clef to the bar line 0.7, key signature 1.1, time signature 1.0) ...
pub const CLEF_REPEAT: f32 = 0.7;
pub const KEY_REPEAT: f32 = 1.1;
pub const TIME_REPEAT: f32 = 1.0;
/// ... and the first note stands further from it than from a bar line inside a line: this
/// much beyond the bar-to-note spring ([`BAR_NOTE`]).
pub const REPEAT_LINE_START_TAIL: f32 = 0.5;

/// A prefatory glyph: staff, role, glyph, x from the start of its group, staff y, scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrefItem {
    pub staff: usize,
    pub role: Role,
    pub code: u32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

/// A group of prefatory glyphs and the width it takes in the line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrefItems {
    pub items: Vec<PrefItem>,
    pub width: f32,
}

/// Prefatory items of a measure for each place it can stand in a line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prefatory {
    /// When the measure starts a line: clef, key signature, and the time signature on the
    /// first measure or at a change; placed from the left end of the staff lines. Its width
    /// includes [`Prefatory::line_start_bar`].
    pub line_start: PrefItems,
    /// When the measure starts a line and a repeat starts with it: the `.|:` after the
    /// header (x of its left edge from the left end of the staff lines). The line before ends
    /// with the line-end part of the bar line ([`ir::BarLine::line_end`]).
    pub line_start_bar: Option<(f32, BarLine)>,
    /// Inside a line: clef changes, placed before the bar line that ends the previous measure.
    pub mid_before: PrefItems,
    /// Inside a line: cancellation naturals, key and time changes after that bar line.
    pub mid_after: PrefItems,
    /// When the measure starts a line: the courtesy clef before the previous line's last bar
    /// line ...
    pub line_end_before: PrefItems,
    /// ... and courtesy cancellation, key and time after it, at the end of the previous line.
    pub line_end_after: PrefItems,
}

/// Clef glyph, its staff position and scale; `change` gives the smaller glyph for a clef
/// change inside a line (SMuFL `*ClefChange`, or the full glyph scaled like them).
pub fn clef_glyph(clef: Clef, change: bool, font: &Font) -> (u32, i32, f32) {
    let small = || {
        let full = bbox(font, G_CLEF, 1.0);
        let ch = bbox(font, G_CLEF_CHANGE, 1.0);
        let r = (ch.y1 - ch.y0) / (full.y1 - full.y0);
        if r.is_finite() && r > 0.3 {
            r
        } else {
            0.7
        }
    };
    let data = clef.data();
    match (change, data.change_glyph) {
        (false, _) => (data.glyph, data.position, 1.0),
        (true, Some(glyph)) => (glyph, data.position, 1.0),
        (true, None) => (data.glyph, data.position, small()),
    }
}

/// Glyphs of a time signature with x offsets and staff y; and the width. `\time 4/4` prints
/// the common-time sign and `\time 2/2` the alla-breve sign: the meaning LilyPond gives the
/// same source by default.
pub fn time_glyphs(time: &TimeSig, font: &Font) -> (Vec<(u32, f32, f32)>, f32) {
    let num = time.num();
    if time.den == 4 && num == 4 && time.groups.len() == 1 {
        let b = bbox(font, TIME_SIG_COMMON, 1.0);
        return (vec![(TIME_SIG_COMMON, -b.x0, 2.0)], b.x1 - b.x0);
    }
    if time.den == 2 && num == 2 && time.groups.len() == 1 {
        let b = bbox(font, TIME_SIG_CUT_COMMON, 1.0);
        return (vec![(TIME_SIG_CUT_COMMON, -b.x0, 2.0)], b.x1 - b.x0);
    }
    let digits = |v: u32| -> Vec<(u32, f32)> {
        let mut out = Vec::new();
        let mut x = 0.0;
        for ch in v.to_string().chars() {
            let code = TIME_SIG_0 + ch.to_digit(10).unwrap_or(0);
            let b = bbox(font, code, 1.0);
            out.push((code, x - b.x0));
            x += b.x1 - b.x0;
        }
        out
    };
    let width_of = |v: &[(u32, f32)]| -> f32 {
        v.last().map_or(0.0, |&(c, x)| x + bbox(font, c, 1.0).x1)
    };
    let (n, d) = (digits(num), digits(time.den));
    let (wn, wd) = (width_of(&n), width_of(&d));
    let w = wn.max(wd);
    let mut out = Vec::new();
    for (c, x) in n {
        out.push((c, x + (w - wn) / 2.0, 1.0));
    }
    for (c, x) in d {
        out.push((c, x + (w - wd) / 2.0, 3.0));
    }
    (out, w)
}

fn key_glyphs(signs: &[KeyAccidental], font: &Font) -> (Vec<(u32, f32, f32)>, f32) {
    let mut out = Vec::new();
    let mut x = 0.0;
    for (k, a) in signs.iter().enumerate() {
        let code = match a.sign {
            Sign::Flat => ACCIDENTAL_FLAT,
            Sign::Sharp => ACCIDENTAL_SHARP,
            Sign::DoubleFlat => ACCIDENTAL_DOUBLE_FLAT,
            Sign::DoubleSharp => ACCIDENTAL_DOUBLE_SHARP,
            _ => ACCIDENTAL_NATURAL,
        };
        let b = bbox(font, code, 1.0);
        if k > 0 {
            x += KEY_ACC_GAP;
        }
        out.push((code, x - b.x0, staff_y(a.pos as f32)));
        x += b.x1 - b.x0;
    }
    (out, x)
}

/// One staff's glyphs of a prefatory component: staff, glyphs (code, dx, staff y), width,
/// scale.
type StaffGlyphs = (usize, Vec<(u32, f32, f32)>, f32, f32);

/// Collects prefatory components (clef, cancellation, key, time), each aligned across the
/// staves and as wide as its widest staff.
struct Builder {
    items: Vec<PrefItem>,
}

impl Builder {
    /// Places one component; `per_staff` gives each staff's glyphs (code, dx, y, scale) and
    /// width. Returns the component's width (0 when no staff has anything).
    fn component(&mut self, x: f32, role: Role, per_staff: Vec<StaffGlyphs>) -> f32 {
        let mut w = 0.0f32;
        for (staff, glyphs, width, scale) in per_staff {
            for (code, dx, y) in glyphs {
                self.items.push(PrefItem { staff, role, code, x: x + dx * scale, y, scale });
            }
            w = w.max(width * scale);
        }
        w
    }
}

/// Prefatory items of measure `index` (see [`Prefatory`]).
pub fn prefatory(piece: &Piece, notated: &Notated, index: usize, font: &Font) -> Prefatory {
    let (Some(m), Some(mn)) = (piece.measures.get(index), notated.measures.get(index)) else {
        return Prefatory::default();
    };
    let staves = piece.staves.len().min(m.staves.len()).min(mn.staves.len());
    let show_time = index == 0 || m.time_change;
    let (tg, tw) = time_glyphs(&m.time, font);
    // A repeat starting here prints its sign after the header when the measure starts a line.
    let repeat_here = index > 0 && piece.measures[index - 1].bar_end.starts_repeat();
    let mut line_start_bar = None;

    // Line start: clef, key, time.
    let line_start = {
        let mut b = Builder { items: Vec::new() };
        let mut x = CLEF_LEFT;
        let clefs: Vec<_> = (0..staves)
            .map(|s| {
                let (code, pos, scale) = clef_glyph(m.staves[s].clef, false, font);
                let bb = bbox(font, code, 1.0);
                (s, vec![(code, -bb.x0, staff_y(pos as f32))], bb.x1 - bb.x0, scale)
            })
            .collect();
        x += b.component(x, Role::Clef, clefs);
        let keys: Vec<_> = (0..staves)
            .filter(|&s| !mn.staves[s].key_signature.is_empty())
            .map(|s| {
                let (g, w) = key_glyphs(&mn.staves[s].key_signature, font);
                (s, g, w, 1.0)
            })
            .collect();
        let has_key = !keys.is_empty();
        if has_key {
            x += CLEF_KEY;
            x += b.component(x, Role::KeySignature, keys);
        }
        if show_time {
            x += if has_key { KEY_TIME } else { CLEF_TIME };
            let times = (0..staves).map(|s| (s, tg.clone(), tw, 1.0)).collect();
            x += b.component(x, Role::TimeSignature, times);
        }
        if repeat_here {
            x += if show_time {
                TIME_REPEAT
            } else if has_key {
                KEY_REPEAT
            } else {
                CLEF_REPEAT
            };
            line_start_bar = Some((x, BarLine::RepeatStart));
            x += bar_width(BarLine::RepeatStart, font);
            PrefItems { items: b.items, width: x + REPEAT_LINE_START_TAIL }
        } else {
            PrefItems { items: b.items, width: x + if show_time { HEADER_TAIL_TIME } else { HEADER_TAIL } }
        }
    };

    // Clef changes: the same small clefs inside a line and as courtesy at a line end.
    let clef_changes = || -> PrefItems {
        let changed: Vec<usize> = (0..staves).filter(|&s| m.staves[s].clef_change).collect();
        if index == 0 || changed.is_empty() {
            return PrefItems::default();
        }
        let mut b = Builder { items: Vec::new() };
        let per: Vec<_> = changed
            .iter()
            .map(|&s| {
                let (code, pos, scale) = clef_glyph(m.staves[s].clef, true, font);
                let bb = bbox(font, code, 1.0);
                (s, vec![(code, -bb.x0, staff_y(pos as f32))], bb.x1 - bb.x0, scale)
            })
            .collect();
        let w = b.component(NOTE_CLEF, Role::Clef, per);
        PrefItems { items: b.items, width: NOTE_CLEF + w + CLEF_BAR }
    };

    // Key and time changes after a bar line (inside a line, or as courtesy at a line end).
    // `tail`: (after a key change, after a time change).
    let key_time_changes = |tail: (f32, f32)| -> PrefItems {
        if index == 0 {
            return PrefItems::default();
        }
        let key_staves: Vec<usize> = (0..staves).filter(|&s| m.staves[s].key_change).collect();
        if key_staves.is_empty() && !m.time_change {
            return PrefItems::default();
        }
        let mut b = Builder { items: Vec::new() };
        let mut x = BAR_CHANGE;
        let cancels: Vec<_> = key_staves
            .iter()
            .filter(|&&s| !mn.staves[s].key_cancellation.is_empty())
            .map(|&s| {
                let (g, w) = key_glyphs(&mn.staves[s].key_cancellation, font);
                (s, g, w, 1.0)
            })
            .collect();
        let has_cancel = !cancels.is_empty();
        x += b.component(x, Role::KeySignature, cancels);
        let keys: Vec<_> = key_staves
            .iter()
            .filter(|&&s| !mn.staves[s].key_signature.is_empty())
            .map(|&s| {
                let (g, w) = key_glyphs(&mn.staves[s].key_signature, font);
                (s, g, w, 1.0)
            })
            .collect();
        if !keys.is_empty() {
            if has_cancel {
                x += CANCEL_KEY;
            }
            x += b.component(x, Role::KeySignature, keys);
        }
        if m.time_change {
            if x > BAR_CHANGE {
                x += KEY_TIME;
            }
            let times = (0..staves).map(|s| (s, tg.clone(), tw, 1.0)).collect();
            x += b.component(x, Role::TimeSignature, times);
        }
        PrefItems { items: b.items, width: x + if m.time_change { tail.1 } else { tail.0 } }
    };

    Prefatory {
        line_start,
        line_start_bar,
        mid_before: clef_changes(),
        mid_after: key_time_changes((CHANGE_TAIL, CHANGE_TAIL_TIME)),
        line_end_before: clef_changes(),
        line_end_after: key_time_changes((COURTESY_TAIL, COURTESY_TAIL)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_table() {
        // The table's density ([`TABLE`]): eighth 2.5, quarter 3.3, half 4.4.
        assert_eq!(duration_space(0.25), 3.3);
        assert_eq!(duration_space(0.125), 2.5);
        assert_eq!(duration_space(1.0 / 16.0), 2.1);
        assert_eq!(duration_space(0.375), 3.85);
        assert_eq!(duration_space(0.5), 4.4);
        assert_eq!(duration_space(1.0), 5.8);
        assert!((duration_space(2.0) - 5.8 * 2f32.sqrt()).abs() < 1e-4);
        assert!((duration_space(1.0 / 64.0) - 1.65).abs() < 1e-6);
        assert_eq!(duration_space(1.0 / 256.0), SPACE_FLOOR);
        // The step per doubling grows with the duration: small below the eighth, about 0.8
        // to 1.1 from the eighth to the half, a little more for long notes.
        for (a, b, lo, hi) in [(0.0625, 0.125, 0.35, 0.45), (0.125, 0.25, 0.75, 0.85), (0.25, 0.5, 1.05, 1.15), (0.5, 1.0, 1.35, 1.45)] {
            let r = duration_space(b) - duration_space(a);
            assert!((lo..=hi).contains(&r), "{a} -> {b}: {r}");
        }
        // Long notes a little roomier (whole / quarter above 1.65), and no value roomier than
        // the bounds of the calibration (eighth 2.5, quarter 3.7, half 4.9).
        let wq = duration_space(1.0) / duration_space(0.25);
        assert!(wq > 1.65 && wq < 1.8, "{wq}");
        assert!(duration_space(0.125) <= 2.5 && duration_space(0.25) <= 3.7 && duration_space(0.5) <= 4.9);
        // Monotone.
        let mut prev = 0.0;
        for k in 0..200 {
            let d = 2f64.powf(-7.0 + k as f64 * 0.05);
            let s = duration_space(d);
            assert!(s >= prev, "{d}: {s} < {prev}");
            prev = s;
        }
    }

    #[test]
    fn rods_over_several_springs_spread_by_force() {
        let mut springs = [
            Spring { ideal: 4.0, min: 2.0, flex: 2.8, squeeze: 2.8, hard: None },
            Spring { ideal: 4.0, min: 2.0, flex: 2.8, squeeze: 2.8, hard: None },
            Spring { ideal: 2.0, min: 1.0, flex: 1.4, squeeze: 1.4, hard: None },
        ];
        // Natural chain 10.0; a rod of 12 stretches all three to one force.
        spread_rod(&mut springs, 12.0);
        let natural: f32 = springs.iter().map(|s| s.ideal).sum();
        assert!((natural - (12.0 + BREATH)).abs() < 1e-3, "{natural}");
        assert!((springs[0].ideal - springs[1].ideal).abs() < 1e-4);
        // Proportional to flexibility: the third grew half as much as the others.
        let (g0, g2) = (springs[0].ideal - 4.0, springs[2].ideal - 2.0);
        assert!((g0 - 2.0 * g2).abs() < 1e-3, "{g0} {g2}");
        // The rod holds at every force.
        for f in [-5.0, -1.0, -0.5, 0.0, 1.0] {
            assert!(chain_len(&springs, f) >= 12.0 - 1e-3, "{f}: {}", chain_len(&springs, f));
        }
        // A rod the minima already meet changes nothing.
        let before = springs;
        spread_rod(&mut springs, 3.0);
        assert_eq!(before, springs);
    }

    #[test]
    fn runs_of_equal_gaps_share_the_extra_space() {
        let plain = Draft { ideal: 2.4, min: 1.5, base: 2.4, rigid: 1.18, dotted: None, flex: None, key: Some((0.0625, 0.0625)) };
        let acc = Draft { ideal: 3.0, min: 2.65, ..plain };
        // Every second gap widened by an accidental: the run becomes even; it keeps its width,
        // or grows where the accidentals' rods need more than the shared length.
        let mut run = [plain, acc, plain, acc, plain, acc, plain, acc];
        let total: f32 = run.iter().map(|d| d.ideal).sum();
        level(&mut run);
        let after: f32 = run.iter().map(|d| d.ideal).sum();
        assert!(after >= total - 1e-4 && after <= total + 0.5, "{total} {after}");
        let (lo, hi) = run.iter().fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d.ideal), b.max(d.ideal)));
        assert!(hi - lo < 0.15, "{lo} .. {hi}");
        assert!(run.iter().all(|d| d.ideal >= d.min + EVEN_BREATH - 1e-5));
        // A lone accidental in a run of eight keeps its own wider gap.
        let mut run = [plain, plain, plain, acc, plain, plain, plain, plain];
        level(&mut run);
        assert_eq!(run[3].ideal, 3.0);
        assert_eq!(run[0].ideal, 2.4);
        // Accidentals whose rods are above the shared length: the plain gaps rise to them.
        let wide = Draft { ideal: 3.05, min: 2.85, ..plain };
        let mut run = [plain, wide, plain, wide, plain, wide, plain, wide];
        level(&mut run);
        assert!(run.iter().all(|d| (d.ideal - 2.95).abs() < 1e-4), "{run:?}");
    }

    #[test]
    fn space_force_matches_the_springs() {
        let springs = [
            Spring { ideal: 3.5, min: 1.5, flex: 2.3, squeeze: 2.3, hard: None },
            Spring { ideal: 1.0, min: 2.0, flex: 0.5, squeeze: 0.5, hard: None },
            Spring { ideal: 1.25, min: 0.9, flex: 0.0, squeeze: 0.0, hard: None },
        ];
        let sf = SpaceForce::new(&springs);
        for f in [-2.0, -1.0, -0.3, 0.0, 0.5, 1.0, 2.0, 3.0] {
            let direct: f32 = springs.iter().map(|s| s.len(f)).sum();
            assert!((sf.width(f) - direct).abs() < 1e-5, "{f}: {} vs {direct}", sf.width(f));
        }
        assert!((sf.min_width() - (1.5 + 2.0 + 1.25)).abs() < 1e-6);
        // With hard lengths below GIVE_FORCE: the same sums, falling to the hard width.
        let given: Vec<Spring> = springs.iter().zip([Some(1.0), None, Some(1.25)]).map(|(s, hard)| Spring { hard, ..*s }).collect();
        let sf = SpaceForce::new(&given);
        let mut last = f32::INFINITY;
        for f in [-1.0, -999.0, -1000.0, -1500.0, -5000.0, -9999.0, -1.0e4, -2.0e4] {
            let direct: f32 = given.iter().map(|s| s.len(f)).sum();
            assert!((sf.width(f) - direct).abs() < 1e-4, "{f}: {} vs {direct}", sf.width(f));
            assert!(direct <= last + 1e-5, "{f}: {direct} after {last}");
            last = direct;
        }
        assert!((sf.min_width() - (1.0 + 2.0 + 1.25)).abs() < 1e-6);
        assert!((sf.width(GIVE_FORCE) - (1.5 + 2.0 + 1.25)).abs() < 1e-4);
    }
}
