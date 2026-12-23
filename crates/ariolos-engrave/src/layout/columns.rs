//! Rhythmic columns of one measure across all staves, and the note groups in them.
//!
//! One column per distinct onset; grace notes get columns of their own before the main column
//! of their onset (the grace note nearest the main note is grace column 1). Per column and
//! staff this file places, relative to the column's x (the left edge of a normal-side
//! notehead of the first voice):
//! - noteheads, with the upper note of a second right of an up stem and the lower note of a
//!   second left of a down stem (Gould, "Chords"; clusters alternate from the stem base);
//!   stemless chords follow their voice's side, else as if stemmed up; heads of other forms in
//!   one chord (drums: a cross beside a normal head) meet the stem at their own anchor;
//! - chords of different voices that start together ([`resolve_voices`]): a unison head of the
//!   same glyph and the same dots is shared; voices a second apart, and unisons that cannot
//!   share, stand side by side with their stems in one line (the up-stem note left), except
//!   that a dotted unison goes right so its dot stays its own; crossed voices (voice 1 below
//!   voice 2) share the column when they clash nowhere (no heads within a second, no stem or
//!   flag reaching the other chord), compact as one chord, else the up chord goes right
//!   and its signs stand left of both chords, never between two heads of one moment; beamed
//!   crossed chords always go apart, since their stems get their length from the beam later; further voices with the same stem side (`\voiceThree` right,
//!   `\voiceFour` left) move until their stems and heads clear the others;
//! - rests of a voice move by whole spaces away from the other voices' notes;
//! - accidentals left of the heads, clear of every head's glyph box ([`ACC_HEAD_GAP`] across,
//!   [`ACC_HEAD_VPAD`] above and below), stacked by their font outlines (box less the SMuFL
//!   cut-outs, so signs tuck into each other), signs an octave apart in one column, in Gould's
//!   zigzag order (top, bottom, second from top, ...) unless another order is clearly
//!   narrower (every order up to [`ACC_SEARCH_LIMIT`] units is tried); signs at one position
//!   in the order of their heads, a sign moved left of the one for the head to its right
//!   where no order keeps them so; every printed sign is placed;
//! - augmentation dots in one column per chord, each in a space, clear of other voices;
//! - ledger lines, merged per column and staff over all voices, extending
//!   `legerLineExtension` past the heads and shortened where an accidental's ink is at their
//!   height;
//! - stems and flags of unbeamed notes ([`super::stems`]); beamed stems get their final end
//!   from [`super::beams`] when the system is drawn; the slash of an unbeamed acciaccatura;
//! - grace notes at [`GRACE_SCALE`] in columns of their own, accidentals included;
//! - tremolo strokes (SMuFL `tremolo1` .. `tremolo5`) centred on the free part of an unbeamed
//!   stem, which grows to hold them; over or under a stemless note; on a beamed stem their
//!   place is set when the beam is drawn;
//! - an arpeggio per staff left of everything else of the column ([`ARPEGGIO_PAD`]);
//! - clef changes inside the measure, at the change size, [`CLEF_NOTE_GAP`] left of the ink of
//!   the first column at or after their onset, so the clef precedes the note it applies to.
//!
//! Whole-bar rests have no column: they are centred in the measure when it is drawn; in a
//! voice they move away from the other voices' notes of the measure.
//! The result is a pure function of the measure, its notation and the font.

use ariolos_score::frac::Frac;

use super::{fadd, frac_f64, staff_y, stems};
use crate::font::{Anchor, Font};
use crate::ir::{self, EventKind, GraceKind, Piece};
use crate::notation::{self, Dir, HeadShape, HeadStyle, MeasureNotation, PrintedAccidental, Sign};
use crate::scene::{PathCmd, Rect};
use crate::smufl::*;

/// Size of grace notes (Gould: about two thirds).
pub const GRACE_SCALE: f32 = 0.7;
/// Accidental to its notehead: near, so the sign reads with its head, and clear of it; the
/// amount: reason open.
pub const ACC_HEAD_GAP: f32 = 0.2;
/// Accidental to a notehead above or below it (a sign under a displaced head, or under the
/// head of another voice), measured from the head's glyph box; times the note's scale.
pub const ACC_HEAD_VPAD: f32 = 0.1;
/// Between stacked accidentals, horizontally.
pub const ACC_ACC_GAP: f32 = 0.1;
/// Between stacked accidentals, vertically. Bravura's sharps a seventh apart keep 0.21 sp,
/// flats a sixth apart only 0.04 sp: those tuck into the cut-out instead of sharing a column
/// (Gould, "Accidentals in chords": a seventh for a shared column).
pub const ACC_ACC_VPAD: f32 = 0.1;
/// Accidental to a stem or flag of another chord.
pub const ACC_STEM_GAP: f32 = 0.15;
/// Up to this many sign units (octave groups count once) the stacking tries every order.
pub const ACC_SEARCH_LIMIT: usize = 6;
/// Another order than Gould's zigzag must save more than this in width (a quarter space,
/// about a quarter of a sign) to be used: smaller savings are not worth the less regular
/// stack.
pub const ACC_WIDTH_TOLERANCE: f32 = 0.25;
/// Notehead edge to the first augmentation dot's edge (MuseScore `dotNoteDistance` 0.5 to
/// the dot's centre).
pub const DOT_GAP: f32 = 0.3;
/// Dot to dot, origin to origin (MuseScore `dotDotDistance` 0.65).
pub const DOT_ADVANCE: f32 = 0.6;
/// Ledger line end to an accidental that shortens it.
pub const LEDGER_ACC_GAP: f32 = 0.1;
/// What a ledger line keeps beyond its head on the side of an accidental: half the font's
/// `legerLineExtension`, so the line still shows on both sides of the head (Gould, "Ledger
/// lines": shortened, not removed, next to an accidental). The accidental keeps
/// [`LEDGER_ACC_GAP`] from that end.
pub const LEDGER_MIN_OVERHANG: f32 = 0.2;
/// Least distance between the stems of two chords with the same stem side in one column, so
/// the two stems read as two; the amount: reason open.
pub const SAME_STEM_GAP: f32 = 0.6;
/// Step and range of the search for a voice's horizontal shift.
const SHIFT_STEP: f32 = 0.05;
const SHIFT_STEPS: usize = 120;
/// Least white between a rest of one voice and the heads and stems of another, vertically, so
/// the rest never touches the other voice; the amount: reason open.
pub const REST_CLEARANCE: f32 = 0.5;
/// SMuFL rests with a ledger line through their line, for whole and half rests outside the
/// staff (`restWholeLegerLine`, `restHalfLegerLine`).
pub const REST_WHOLE_LEGER: u32 = 0xE4F4;
pub const REST_HALF_LEGER: u32 = 0xE4F5;
/// SMuFL `wiggleArpeggiatoUp`: one horizontal wiggle segment, repeated every `repeatOffset`
/// and turned upright for an arpeggio (SMuFL "Multi-segment lines").
pub const WIGGLE_ARPEGGIATO_UP: u32 = 0xEAA9;
/// Bravura's `repeatOffset` of [`WIGGLE_ARPEGGIATO_UP`], used when the font layer has not
/// loaded the anchor.
const WIGGLE_REPEAT: f32 = 1.02;
/// Arpeggio to the chord's leftmost ink: heads, accidentals, ledger lines, from the sign's box
/// to the chord's (reason open).
pub const ARPEGGIO_PAD: f32 = 0.5;
/// The arpeggio's segments start this far below the lowest head's centre and run up in whole
/// segments until they reach the highest head's centre, so the sign spans every head of the
/// chord; the amount below: reason open.
pub const ARPEGGIO_BELOW: f32 = 0.5;
/// White between a clef change and the ink of the note it precedes: less than before it, so
/// it reads as belonging to that note (Gould: immediately before the note it affects).
pub const CLEF_NOTE_GAP: f32 = 0.5;
/// Head centre to the nearest tremolo stroke's box, along the stem, at least: half a head and
/// a quarter space of white, so the strokes stand clear of the head.
pub const TREMOLO_HEAD_CLEAR: f32 = 0.8;
/// Strokes to the end of an unflagged stem or to the innermost beam, and to a flag's box
/// (reason open).
pub const TREMOLO_TIP_CLEAR: f32 = 0.38;
pub const TREMOLO_FLAG_CLEAR: f32 = 0.25;
/// Head edge to the strokes over or under a stemless note (reason open).
pub const TREMOLO_STEMLESS_GAP: f32 = 0.5;

/// The columns of one measure.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureColumns {
    /// Sorted by onset; grace columns before the main column of the same onset.
    pub columns: Vec<Column>,
    /// Whole-bar rests (`R`), centred in the measure when drawn.
    pub measure_rests: Vec<MeasureRestLayout>,
    /// Measure length in whole notes.
    pub length: f64,
    /// Number of staves of the piece.
    pub staves: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub onset: Frac,
    /// 0 for the main column; k for the k-th grace column before it (1 = nearest).
    pub grace: u16,
    /// Exact remaining grace time before the main onset; zero for the main column.
    pub grace_before: Frac,
    /// Onset in whole notes.
    pub time: f64,
    /// Shortest duration sounding at this column (started here or held), in whole notes: the
    /// duration that rules the following gap (Gourlay). `None` for grace columns.
    pub shortest: Option<f64>,
    pub notes: Vec<NoteLayout>,
    pub ledgers: Vec<LedgerLine>,
    /// Clef changes inside the measure that stand before this column (at most one per staff).
    pub clefs: Vec<ClefLayout>,
    /// Arpeggio signs left of the chords of this column (at most one per staff).
    pub arpeggios: Vec<ArpeggioLayout>,
    /// Short written ties with one endpoint, in column coordinates.
    pub half_ties: Vec<super::ties::HalfTie>,
    /// Per staff; includes the clefs and arpeggios.
    pub extents: Vec<StaffExtent>,
}

/// A clef change inside a measure, drawn at the smaller change size ([`spacing::clef_glyph`])
/// left of the column it precedes. Glyph origin relative to the column x, staff y.
///
/// [`spacing::clef_glyph`]: super::spacing::clef_glyph
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClefLayout {
    pub staff: usize,
    /// Index in this measure's clef_changes, retained even when two changes share an onset.
    pub change: usize,
    pub glyph: u32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    /// Box of the glyph, relative to the column x, staff y.
    pub bounds: Rect,
}

/// An arpeggio sign: a vertical wavy line whose right edge is at `x` (relative to the column
/// x), `width` wide, from `y_bottom` up to `y_top` (staff y), belonging to the chord
/// (`voice`, `event`). Drawn from [`WIGGLE_ARPEGGIATO_UP`] segments turned upright.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioLayout {
    pub staff: usize,
    pub voice: usize,
    pub event: usize,
    pub x: f32,
    pub width: f32,
    pub y_top: f32,
    pub y_bottom: f32,
}

impl ArpeggioLayout {
    pub fn bounds(&self) -> Rect {
        Rect::new(self.x - self.width, self.y_top, self.x, self.y_bottom)
    }
}

/// Tremolo strokes through the stem of one note (`c'4:32`), or above or below a stemless note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloLayout {
    /// Number of strokes (1 to 5).
    pub strokes: u8,
    /// Glyph origin x (the strokes' centre in SMuFL): the stem's centre line, or the head's
    /// centre for a stemless note.
    pub x: f32,
    /// Staff y of the glyph origin; for a beamed note an estimate, set when the beam is drawn.
    pub y: f32,
    /// On a beamed stem: short flat strokes, placed between head and beam at drawing time.
    pub beamed: bool,
}

/// Ink of a column on one staff, relative to the column's x and in staff y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffExtent {
    pub used: bool,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Default for StaffExtent {
    fn default() -> Self {
        StaffExtent { used: false, left: 0.0, right: 0.0, top: 0.0, bottom: 4.0 }
    }
}

impl StaffExtent {
    pub fn add(&mut self, r: Rect) {
        if !self.used {
            *self = StaffExtent { used: true, left: r.x0, right: r.x1, top: r.y0, bottom: r.y1 };
            return;
        }
        self.left = self.left.min(r.x0);
        self.right = self.right.max(r.x1);
        self.top = self.top.min(r.y0);
        self.bottom = self.bottom.max(r.y1);
    }
}

/// One event (chord or rest) in a column. Coordinates relative to the column x, staff y.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteLayout {
    /// Index into [`ir::Measure::voices`] (and [`MeasureNotation::voices`]).
    pub voice: usize,
    /// Index into the voice's events.
    pub event: usize,
    pub staff: usize,
    /// Voice number on the staff: the `<< \\ >>` branch or the stream's voice role (1 to 4;
    /// odd up, even down); 0 for a single voice.
    pub layer: u8,
    /// 1.0, or [`GRACE_SCALE`] for grace notes.
    pub scale: f32,
    /// Heads from the lowest to the highest.
    pub heads: Vec<HeadLayout>,
    pub rest: Option<RestLayout>,
    pub accidentals: Vec<AccidentalLayout>,
    pub dot_count: u8,
    pub dots: Vec<DotLayout>,
    pub stem: Option<StemLayout>,
    /// Flag of an unbeamed note.
    pub flag: Option<FlagLayout>,
    /// Slash through the flag of an unbeamed acciaccatura.
    pub slash: Option<SlashLayout>,
    /// Tremolo strokes ([`ir::Mark::Tremolo`]).
    pub tremolo: Option<TremoloLayout>,
    /// Flags from the duration (beams when beamed).
    pub flags: u8,
    /// Member of a beam group (index into the voice's beam groups).
    pub beam: Option<usize>,
    pub voice_dir: Option<Dir>,
    /// The staff of the hand that plays it, for the side of its fingerings: its voice's own,
    /// also after a `\change Staff`.
    pub hand: usize,
    /// Set when its stem runs towards the other staff, to a beam over notes of both: the steps
    /// free on the side of its head, up to the next note of another voice (`i32::MAX` without
    /// one). Its articulations and fingerings keep to that side where it has room for them.
    pub head_room: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadLayout {
    /// Index of the head in the IR chord.
    pub index: usize,
    pub pos: i32,
    /// Left edge.
    pub x: f32,
    pub glyph: u32,
    pub width: f32,
    /// On the other side of the stem (a second in a chord).
    pub displaced: bool,
    pub accidental: Option<PrintedAccidental>,
    /// Alteration of the written pitch in semitones (equal positions with different
    /// alterations never share a head).
    pub alter: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccidentalLayout {
    /// Index of the head in the IR chord.
    pub head: usize,
    pub pos: i32,
    /// Glyphs left to right with their x (parentheses included).
    pub glyphs: Vec<(u32, f32)>,
    /// Box of all glyphs, staff y.
    pub bounds: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DotLayout {
    pub x: f32,
    pub pos: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestLayout {
    pub fixed: bool,
    pub glyph: u32,
    pub x: f32,
    pub pos: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemLayout {
    pub dir: Dir,
    /// Centre line of the stem.
    pub x: f32,
    /// Staff y where the stem leaves the farthest head.
    pub base_y: f32,
    /// Staff y of the stem end (for beamed notes a first estimate; the beam sets it).
    pub tip_y: f32,
    /// Head nearest the stem end, and the farthest one (staff positions).
    pub near_pos: i32,
    pub far_pos: i32,
    pub thickness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlagLayout {
    pub glyph: u32,
    pub x: f32,
    pub y: f32,
}

/// A straight stroke from (x0, y0) to (x1, y1), centre line, staff y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlashLayout {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub thickness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LedgerLine {
    pub staff: usize,
    pub pos: i32,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasureRestLayout {
    pub voice: usize,
    pub event: usize,
    pub staff: usize,
    pub glyph: u32,
    pub pos: i32,
    /// Width of the rest itself (the ledger line of [`REST_WHOLE_LEGER`] reaches beyond it).
    pub width: f32,
}

/// Glyph of a notehead by duration ([`HeadShape`]) and form ([`HeadStyle`], drum heads). Of
/// the drum forms' breves only the cross's is in [`crate::smufl`]; a breve of another drum
/// form takes that form's whole head.
pub fn head_glyph(shape: HeadShape, style: HeadStyle) -> u32 {
    use HeadShape::{Black, DoubleWhole, Half, Whole};
    match (style, shape) {
        (HeadStyle::Normal, DoubleWhole) => NOTEHEAD_DOUBLE_WHOLE,
        (HeadStyle::Normal, Whole) => NOTEHEAD_WHOLE,
        (HeadStyle::Normal, Half) => NOTEHEAD_HALF,
        (HeadStyle::Normal, Black) => NOTEHEAD_BLACK,
        (HeadStyle::X, DoubleWhole) => NOTEHEAD_X_DOUBLE_WHOLE,
        (HeadStyle::X, Whole) => NOTEHEAD_X_WHOLE,
        (HeadStyle::X, Half) => NOTEHEAD_X_HALF,
        (HeadStyle::X, Black) => NOTEHEAD_X_BLACK,
        (HeadStyle::CircleX, DoubleWhole | Whole) => NOTEHEAD_CIRCLE_X_WHOLE,
        (HeadStyle::CircleX, Half) => NOTEHEAD_CIRCLE_X_HALF,
        (HeadStyle::CircleX, Black) => NOTEHEAD_CIRCLE_X,
        (HeadStyle::Triangle, DoubleWhole | Whole) => NOTEHEAD_TRIANGLE_UP_WHOLE,
        (HeadStyle::Triangle, Half) => NOTEHEAD_TRIANGLE_UP_HALF,
        (HeadStyle::Triangle, Black) => NOTEHEAD_TRIANGLE_UP_BLACK,
        (HeadStyle::Diamond, DoubleWhole | Whole) => NOTEHEAD_DIAMOND_WHOLE,
        (HeadStyle::Diamond, Half) => NOTEHEAD_DIAMOND_HALF,
        (HeadStyle::Diamond, Black) => NOTEHEAD_DIAMOND_BLACK,
    }
}

/// Glyph of a rest by its duration base (-1 breve .. 7 128th).
pub fn rest_glyph(base: i8) -> u32 {
    match base {
        i8::MIN..=-1 => REST_DOUBLE_WHOLE,
        0 => REST_WHOLE,
        1 => REST_HALF,
        2 => REST_QUARTER,
        3 => REST_8TH,
        4 => REST_16TH,
        5 => REST_32ND,
        6 => REST_64TH,
        _ => REST_128TH,
    }
}

/// Whole and half rests need a short line wherever their origin has no staff line beneath
/// it. A written rest position may also lie in a space between two staff lines.
pub fn rest_glyph_at(glyph: u32, pos: i32) -> u32 {
    let needs_line = pos.abs() > 4 || pos.rem_euclid(2) != 0;
    match glyph {
        REST_WHOLE if needs_line => REST_WHOLE_LEGER,
        REST_HALF if needs_line => REST_HALF_LEGER,
        g => g,
    }
}

/// Flag glyph for a number of flags and a direction.
pub fn flag_glyph(flags: u8, dir: Dir) -> u32 {
    let up = dir == Dir::Up;
    match (flags.clamp(1, 5), up) {
        (1, true) => FLAG_8TH_UP,
        (1, false) => FLAG_8TH_DOWN,
        (2, true) => FLAG_16TH_UP,
        (2, false) => FLAG_16TH_DOWN,
        (3, true) => FLAG_32ND_UP,
        (3, false) => FLAG_32ND_DOWN,
        (4, true) => FLAG_64TH_UP,
        (4, false) => FLAG_64TH_DOWN,
        (_, true) => FLAG_128TH_UP,
        (_, false) => FLAG_128TH_DOWN,
    }
}

/// Glyph of an accidental sign (SMuFL has single glyphs for LilyPond's extra naturals).
pub fn accidental_glyph(sign: Sign) -> u32 {
    match sign {
        Sign::DoubleFlat => ACCIDENTAL_DOUBLE_FLAT,
        Sign::Flat => ACCIDENTAL_FLAT,
        Sign::Natural => ACCIDENTAL_NATURAL,
        Sign::Sharp => ACCIDENTAL_SHARP,
        Sign::DoubleSharp => ACCIDENTAL_DOUBLE_SHARP,
        Sign::NaturalFlat => ACCIDENTAL_NATURAL_FLAT,
        Sign::NaturalSharp => ACCIDENTAL_NATURAL_SHARP,
    }
}

/// Font box of a glyph, scaled; a 1 x 1 box when the font lacks it.
pub fn bbox(font: &Font, code: u32, scale: f32) -> Rect {
    let b = font.bbox(code).unwrap_or(Rect::new(0.0, -0.5, 1.0, 0.5));
    Rect::new(b.x0 * scale, b.y0 * scale, b.x1 * scale, b.y1 * scale)
}

/// A horizontal slice of a glyph's ink: between `y0` and `y1` it lies within `x0..x1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

/// The ink of a glyph drawn at (0, 0) as horizontal bands, y down: its font box less the
/// rectangles its SMuFL cut-out anchors leave empty at the corners (`cutOutNE` is the inner
/// corner of the empty top-right rectangle, and so on). Without cut-outs: the box.
pub fn glyph_bands(font: &Font, code: u32, scale: f32) -> Vec<Band> {
    let b = bbox(font, code, scale);
    let cut = |a: Anchor| font.anchor(code, a).map(|(x, y)| (x * scale, y * scale));
    let (ne, se, sw, nw) = (cut(Anchor::CutOutNE), cut(Anchor::CutOutSE), cut(Anchor::CutOutSW), cut(Anchor::CutOutNW));
    let mut ys = vec![b.y0, b.y1];
    for c in [ne, se, sw, nw].into_iter().flatten() {
        if c.1 > b.y0 && c.1 < b.y1 {
            ys.push(c.1);
        }
    }
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    let mut out = Vec::with_capacity(ys.len());
    for w in ys.windows(2) {
        let (y0, y1) = (w[0], w[1]);
        if y1 - y0 < 1e-4 {
            continue;
        }
        let m = (y0 + y1) / 2.0;
        let (mut x0, mut x1) = (b.x0, b.x1);
        // Above a north corner's y, below a south corner's y, the corner's rectangle is empty.
        if let Some((cx, _)) = nw.filter(|c| m < c.1) {
            x0 = x0.max(cx);
        }
        if let Some((cx, _)) = sw.filter(|c| m > c.1) {
            x0 = x0.max(cx);
        }
        if let Some((cx, _)) = ne.filter(|c| m < c.1) {
            x1 = x1.min(cx);
        }
        if let Some((cx, _)) = se.filter(|c| m > c.1) {
            x1 = x1.min(cx);
        }
        if x1 > x0 {
            out.push(Band { x0, x1, y0, y1 });
        }
    }
    out
}

struct Ev {
    voice: usize,
    event: usize,
    staff: usize,
    onset: Frac,
    grace_before: Frac,
    layer: u8,
}

/// The columns of measure `index`.
pub fn measure_columns(piece: &Piece, index: usize, notation: &MeasureNotation, font: &Font) -> MeasureColumns {
    // A repeat tie meeting an incoming tie, or a tie crossing a clef change,
    // needs the complete link, including the neighbouring measure.
    let has_repeat = piece.measures.get(index).is_some_and(|m| m.voices.iter()
        .flat_map(|v| &v.events).flat_map(|e| &e.marks).any(|m| matches!(m, ir::Mark::RepeatTie { .. })));
    let near_change = piece.measures.iter().skip(index.saturating_sub(1)).take(3)
        .any(|m| !m.clef_changes.is_empty() || m.staves.iter().any(|s| s.clef_change));
    let links = if has_repeat || near_change {
        super::ties::collect(piece, &crate::notation::notate(piece), (index + 2).min(piece.measures.len()))
    } else {
        Vec::new()
    };
    columns_with_ties(piece, index, notation, font, &links)
}

pub(super) fn columns_with_ties(piece: &Piece, index: usize, notation: &MeasureNotation, font: &Font, links: &[super::ties::TieLink]) -> MeasureColumns {
    let staves = piece.staves.len().max(1);
    let Some(m) = piece.measures.get(index) else {
        return MeasureColumns { columns: Vec::new(), measure_rests: Vec::new(), length: 1.0, staves };
    };
    let mut evs: Vec<Ev> = Vec::new();
    let mut measure_rests: Vec<(MeasureRestLayout, Option<Dir>, u8)> = Vec::new();
    for (vi, vm) in m.voices.iter().enumerate() {
        let Some(vn) = notation.voices.get(vi) else { continue };
        let voice = piece.voices.get(vm.voice);
        let role = voice.and_then(|v| v.role).unwrap_or(0);
        for (ei, e) in vm.events.iter().enumerate() {
            let Some(en) = vn.events.get(ei) else { continue };
            let staff = piece.staff_of(vm.voice, e).min(staves - 1);
            match &en.item {
                notation::Item::Spacer => continue,
                notation::Item::Chord(h) if h.is_empty() => continue,
                notation::Item::MeasureRest(r) => {
                    let glyph = rest_glyph(r.glyph);
                    let width = bbox(font, glyph, 1.0).x1;
                    let rest = MeasureRestLayout { voice: vi, event: ei, staff, glyph, pos: r.pos, width };
                    let layer = if e.sub > 0 { e.sub } else { role };
                    measure_rests.push((rest, en.voice_dir, layer));
                    continue;
                }
                _ => {}
            }
            let layer = if e.sub > 0 { e.sub } else { role };
            evs.push(Ev { voice: vi, event: ei, staff, onset: e.onset, grace_before: e.grace_before, layer });
        }
    }

    let mut keys: Vec<(Frac, Frac)> = evs.iter().map(|e| (e.onset, e.grace_before)).collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    keys.dedup();

    let mut ranks = Vec::with_capacity(keys.len());
    let mut last_onset = None;
    let mut rank = 0u16;
    for &(onset, grace) in keys.iter().rev() {
        if last_onset != Some(onset) { rank = 0; last_onset = Some(onset); }
        if !grace.is_zero() { rank = rank.saturating_add(1); }
        ranks.push(rank);
    }
    ranks.reverse();
    let mut columns: Vec<Column> = keys
        .iter().zip(ranks)
        .map(|(&(onset, grace_before), grace)| Column {
            onset,
            grace,
            grace_before,
            time: frac_f64(onset),
            shortest: None,
            notes: Vec::new(),
            ledgers: Vec::new(),
            clefs: Vec::new(),
            arpeggios: Vec::new(),
            half_ties: Vec::new(),
            extents: vec![StaffExtent::default(); staves],
        })
        .collect();

    for ev in &evs {
        let Ok(ci) = keys.binary_search_by(|k| k.0.cmp(&ev.onset).then(ev.grace_before.cmp(&k.1))) else { continue };
        let e = &m.voices[ev.voice].events[ev.event];
        let en = &notation.voices[ev.voice].events[ev.event];
        if let Some(mut n) = note_layout(font, ev, e, en) {
            let vm = &m.voices[ev.voice];
            n.hand = piece.voices.get(vm.voice).map_or(ev.staff, |v| v.staff);
            if let Some(b) = en.beam.and_then(|g| notation.voices[ev.voice].beams.get(g)) {
                let reaches = b.events.iter().map(|&i| piece.staff_of(vm.voice, &vm.events[i])).any(|s| match en.stem {
                    Some(Dir::Up) => s < ev.staff,
                    Some(Dir::Down) => s > ev.staff,
                    None => false,
                });
                n.head_room = reaches.then_some(i32::MAX);
            }
            columns[ci].notes.push(n);
        }
    }

    for col in &mut columns {
        for i in 0..col.notes.len() {
            let n = &col.notes[i];
            if n.head_room.is_none() {
                continue;
            }
            // Steps outwards on the side of the head: up for a stem down.
            let out = if n.stem.is_some_and(|s| s.dir == Dir::Down) { 1 } else { -1 };
            let Some(edge) = n.heads.iter().map(|h| h.pos * out).max() else { continue };
            let others = col.notes.iter().filter(|o| o.voice != n.voice && o.staff == n.staff);
            let next = others.flat_map(|o| &o.heads).map(|h| h.pos * out - edge).filter(|&d| d > 0).min();
            col.notes[i].head_room = Some(next.unwrap_or(i32::MAX));
        }
        for s in 0..staves {
            arrange_staff(font, col, s);
            super::ties::place_half_ties(m, notation, col, s, font, |voice, event, head| {
                let target = super::ties::NoteRef { measure: index, voice, event };
                links.iter().find(|tie| tie.to == Some((target, head))).map(|tie| tie.dir)
            });
            place_arpeggio(font, m, col, s);
        }
        if col.grace == 0 {
            col.shortest = shortest_at(m, notation, col.onset);
        }
    }
    super::ties::place_clef_halves(index, &mut columns, links, font.defaults());
    place_clefs(font, m, &mut columns);

    let measure_rests = measure_rests
        .into_iter()
        .map(|(mut r, dir, layer)| {
            place_measure_rest(font, &mut r, dir, layer, &columns);
            r
        })
        .collect();

    MeasureColumns { columns, measure_rests, length: frac_f64(m.length), staves }
}

/// The notation of measure `index` when it starts a line, where that differs from
/// `notation`: a head tied over the bar line from the line before prints its accidental again
/// at the start of the new line (Gould, "Ties": the accidental is restated where a tied note
/// continues on a new system). The sign is the one the note would carry untied as the first note of
/// the measure: against the key, or a grace note at the same onset on the same line and
/// octave; tied heads of that first moment that share a line and octave but differ in
/// alteration each print theirs, as struck ones do. `None` when nothing changes. Later notes
/// of the measure keep the signs [`crate::notation`] gave them (it decides before line
/// breaking, so its result does not depend on the breaks and is cached per measure).
pub fn line_start_notation(piece: &Piece, index: usize, notation: &MeasureNotation) -> Option<MeasureNotation> {
    let m = piece.measures.get(index)?;
    if index == 0 {
        return None;
    }
    // (staff, octave, step, alteration) of the main heads of the first moment.
    let mut first: Vec<(usize, i8, u8, i8)> = Vec::new();
    for vm in &m.voices {
        for e in vm.events.iter().filter(|e| e.onset == Frac::ZERO && e.grace.is_none()) {
            let staff = piece.staff_of(vm.voice, e);
            if let EventKind::Chord(heads) = &e.kind {
                first.extend(heads.iter().filter_map(|h| h.pitch()).map(|p| (staff, p.octave, p.step, p.alter)));
            }
        }
    }
    let mut out: Option<MeasureNotation> = None;
    for (vi, vm) in m.voices.iter().enumerate() {
        for (ei, e) in vm.events.iter().enumerate() {
            if e.onset != Frac::ZERO || e.grace.is_some() {
                continue;
            }
            let staff = piece.staff_of(vm.voice, e);
            if piece.staves.get(staff).is_some_and(|st| st.kind == ir::StaffKind::Drum) {
                continue;
            }
            let Some(attrs) = m.staves.get(staff) else { continue };
            let key = notation::key_alters(attrs.key);
            let EventKind::Chord(heads) = &e.kind else { continue };
            let Some(notation::Item::Chord(hn)) = notation.voices.get(vi).and_then(|v| v.events.get(ei)).map(|n| &n.item) else {
                continue;
            };
            for (hi, h) in heads.iter().enumerate() {
                let Some(printed) = hn.get(hi) else { continue };
                if !printed.tied || printed.accidental.is_some() {
                    continue;
                }
                let Some(p) = h.pitch() else { continue };
                let memory = grace_alter(piece, m, staff, p).unwrap_or(key[usize::from(p.step.min(6))]);
                let differ = first.iter().any(|&(s, o, st, a)| (s, o, st) == (staff, p.octave, p.step) && a != p.alter);
                if p.alter == memory && !differ {
                    continue;
                }
                let restore = p.alter != 0 && memory.signum() == p.alter.signum() && p.alter.abs() < memory.abs();
                let sign = match p.alter {
                    0 => Sign::Natural,
                    1 if restore => Sign::NaturalSharp,
                    -1 if restore => Sign::NaturalFlat,
                    1 => Sign::Sharp,
                    -1 => Sign::Flat,
                    a if a >= 2 => Sign::DoubleSharp,
                    _ => Sign::DoubleFlat,
                };
                let o = out.get_or_insert_with(|| notation.clone());
                if let notation::Item::Chord(hs) = &mut o.voices[vi].events[ei].item {
                    hs[hi].accidental = Some(PrintedAccidental { sign, cautionary: false });
                }
            }
        }
    }
    out
}

/// The alteration of the last grace note at onset 0 of the measure on `staff` with the line
/// and octave of `p`: what the accidental memory holds when the main notes start.
fn grace_alter(piece: &Piece, m: &ir::Measure, staff: usize, p: ir::Pitch) -> Option<i8> {
    let mut found = None;
    for vm in &m.voices {
        for e in vm.events.iter().filter(|e| e.grace.is_some() && e.onset == Frac::ZERO && piece.staff_of(vm.voice, e) == staff) {
            if let EventKind::Chord(hs) = &e.kind {
                for h in hs.iter().filter_map(|h| h.pitch()).filter(|h| h.octave == p.octave && h.step == p.step) {
                    found = Some(h.alter);
                }
            }
        }
    }
    found
}

/// Shortest duration among the chords and rests sounding at `t` (whole-bar rests count with
/// the measure length).
fn shortest_at(m: &ir::Measure, notation: &MeasureNotation, t: Frac) -> Option<f64> {
    let mut best: Option<Frac> = None;
    for (vi, vm) in m.voices.iter().enumerate() {
        let Some(vn) = notation.voices.get(vi) else { continue };
        for (ei, e) in vm.events.iter().enumerate() {
            if e.grace.is_some() {
                continue;
            }
            if matches!(vn.events.get(ei).map(|n| &n.item), Some(notation::Item::Spacer) | None) {
                continue;
            }
            let dur = if matches!(e.kind, EventKind::MeasureRest) { m.length } else { e.dur };
            if dur <= Frac::ZERO {
                continue;
            }
            let end = fadd(e.onset, dur);
            if e.onset <= t && t < end && best.is_none_or(|b| dur < b) {
                best = Some(dur);
            }
        }
    }
    best.map(frac_f64)
}

/// Heads, stem and flag of one chord, or the rest; accidentals, dots and ledgers come per
/// staff in [`arrange_staff`].
fn note_layout(font: &Font, ev: &Ev, e: &ir::Event, en: &notation::EventNotation) -> Option<NoteLayout> {
    let scale = if e.grace.is_some() { GRACE_SCALE } else { 1.0 };
    let mut n = NoteLayout {
        voice: ev.voice,
        event: ev.event,
        staff: ev.staff,
        layer: ev.layer,
        scale,
        heads: Vec::new(),
        rest: None,
        accidentals: Vec::new(),
        dot_count: en.dots,
        dots: Vec::new(),
        stem: None,
        flag: None,
        slash: None,
        tremolo: None,
        flags: en.flags,
        beam: en.beam,
        voice_dir: en.voice_dir,
        hand: ev.staff,
        head_room: None,
    };
    match &en.item {
        notation::Item::Rest(r) => {
            let glyph = rest_glyph_at(rest_glyph(r.glyph), r.pos);
            let b = bbox(font, glyph, scale);
            // Centred on a black notehead.
            let head_w = bbox(font, NOTEHEAD_BLACK, scale).x1;
            n.rest = Some(RestLayout { glyph, x: (head_w - (b.x1 - b.x0)) / 2.0 - b.x0, pos: r.pos, fixed: r.fixed });
            Some(n)
        }
        notation::Item::Chord(heads) if !heads.is_empty() => {
            let alters: Vec<i8> = match &e.kind {
                EventKind::Chord(h) => h.iter().map(|x| x.pitch().map_or(0, |p| p.alter)).collect(),
                _ => Vec::new(),
            };
            let mut sorted: Vec<(usize, &notation::HeadNotation)> = heads.iter().enumerate().collect();
            sorted.sort_by_key(|(i, h)| (h.pos, *i));
            let glyph = head_glyph(sorted[0].1.shape, sorted[0].1.style);
            let width = bbox(font, glyph, scale).x1;
            // A stemless chord in a voice lays out its seconds on its voice's side, as a
            // stemmed chord of that voice would.
            let side = en.stem.or(en.voice_dir).unwrap_or(Dir::Up);
            let t = stems::stem_thickness(font) * scale;
            let shift = if en.stem.is_some() { width - t / 2.0 } else { width };
            let displaced = second_sides(&sorted.iter().map(|(_, h)| h.pos).collect::<Vec<_>>(), side);
            for (k, (i, h)) in sorted.iter().enumerate() {
                let g = head_glyph(h.shape, h.style);
                let w = bbox(font, g, scale).x1;
                // Heads of other forms (drums: crosses, triangles, diamonds beside normal heads)
                // meet the stem at their own anchor; without a stem they are centred on the
                // first head. Equal glyphs (every pitched chord) stay at 0 and `shift`.
                let x = match (displaced[k], en.stem) {
                    _ if g == glyph => match (displaced[k], side) {
                        (false, _) => 0.0,
                        (true, Dir::Up) => shift,
                        (true, Dir::Down) => -shift,
                    },
                    (false, Some(dir)) => stems::attachment(font, glyph, dir, scale).0 - stems::attachment(font, g, dir, scale).0,
                    (true, Some(Dir::Up)) => shift,
                    (true, Some(Dir::Down)) => t / 2.0 - w,
                    (false, None) => (width - w) / 2.0,
                    (true, None) => match side {
                        Dir::Up => width,
                        Dir::Down => -w,
                    },
                };
                n.heads.push(HeadLayout {
                    index: *i,
                    pos: h.pos,
                    x,
                    glyph: g,
                    width: w,
                    displaced: displaced[k],
                    accidental: h.accidental,
                    alter: alters.get(*i).copied().unwrap_or(0),
                });
            }
            let strokes = tremolo_strokes(e, en.flags);
            let low = sorted[0].1.pos;
            let high = sorted[sorted.len() - 1].1.pos;
            if let Some(dir) = en.stem {
                let (far, near) = match dir {
                    Dir::Up => (low, high),
                    Dir::Down => (high, low),
                };
                let (sx, _) = stems::attachment(font, glyph, dir, scale);
                // The stem starts at the far head's own anchor (a drum chord mixes forms).
                let far_glyph = match dir {
                    Dir::Up => glyph,
                    Dir::Down => n.heads.iter().rev().find(|h| h.pos == far).map_or(glyph, |h| h.glyph),
                };
                let (_, sy) = stems::attachment(font, far_glyph, dir, scale);
                let grace = e.grace.is_some();
                let tip = stems::unbeamed_tip(font, near, dir, en.flags, grace, scale);
                let mut stem = StemLayout {
                    dir,
                    x: sx,
                    base_y: staff_y(far as f32) + sy,
                    tip_y: staff_y(tip),
                    near_pos: near,
                    far_pos: far,
                    thickness: t,
                };
                if strokes > 0 {
                    n.tremolo = Some(if en.beam.is_some() {
                        TremoloLayout { strokes, x: stem.x, y: (stem.base_y + stem.tip_y) / 2.0, beamed: true }
                    } else {
                        stem_strokes(font, &mut stem, strokes, en.flags, scale)
                    });
                }
                if en.flags > 0 && en.beam.is_none() {
                    let code = flag_glyph(en.flags, dir);
                    let (fx, fy) = stems::flag_origin(font, code, dir, stem.x, stem.tip_y, scale);
                    n.flag = Some(FlagLayout { glyph: code, x: fx, y: fy });
                    if matches!(e.grace, Some(GraceKind::Acciaccatura | GraceKind::Slashed)) {
                        n.slash = grace_slash(font, code, dir, (fx, fy), scale, t);
                    }
                }
                n.stem = Some(stem);
            } else if strokes > 0 {
                // Stemless (whole notes, breves): over or under the heads, on the side a stem
                // would take (Gould, "Tremolos"), so a middle-line note has them below.
                let pos: Vec<i32> = sorted.iter().map(|(_, h)| h.pos).collect();
                let dir = en.voice_dir.unwrap_or_else(|| notation::lone_stem_dir(&pos));
                let code = tremolo_glyph(strokes);
                let b = bbox(font, code, scale);
                let s = dir.sign() as f32;
                let edge = if dir == Dir::Up { staff_y(high as f32) - 0.5 * scale } else { staff_y(low as f32) + 0.5 * scale };
                let y = edge - s * (TREMOLO_STEMLESS_GAP * scale + (b.y1 - b.y0) / 2.0) - (b.y0 + b.y1) / 2.0;
                let x = n.heads.iter().find(|h| !h.displaced).map_or(width / 2.0, |h| h.x + h.width / 2.0);
                n.tremolo = Some(TremoloLayout { strokes, x, y, beamed: false });
            }
            Some(n)
        }
        _ => None,
    }
}

/// Strokes of a single-note tremolo (`c'4:32`): `log2(division) - 2` less the note's own
/// flags or beams (Gould, "Tremolos": an eighth with a 32nd tremolo has two strokes); 0 to 5.
pub fn tremolo_strokes(e: &ir::Event, flags: u8) -> u8 {
    let Some(division) = e.marks.iter().find_map(|m| match m {
        ir::Mark::Tremolo { division } => Some(*division),
        _ => None,
    }) else {
        return 0;
    };
    let log = 31 - division.max(1).leading_zeros() as i32;
    (log - 2 - i32::from(flags)).clamp(0, 5) as u8
}

/// SMuFL `tremolo1` .. `tremolo5`: strokes centred on their origin.
pub fn tremolo_glyph(strokes: u8) -> u32 {
    match strokes {
        0 | 1 => TREMOLO_1,
        2 => TREMOLO_2,
        3 => TREMOLO_3,
        4 => TREMOLO_4,
        _ => TREMOLO_5,
    }
}

/// Strokes on an unbeamed stem, towards its end: [`TREMOLO_TIP_CLEAR`]
/// from the end (or [`TREMOLO_FLAG_CLEAR`] from the flag's box), at least
/// [`TREMOLO_HEAD_CLEAR`] from the nearest head; the stem grows when they do not fit (Gould,
/// "Tremolos": lengthen the stem for three strokes or more).
fn stem_strokes(font: &Font, stem: &mut StemLayout, strokes: u8, flags: u8, scale: f32) -> TremoloLayout {
    let code = tremolo_glyph(strokes);
    let b = bbox(font, code, scale);
    let s = stem.dir.sign() as f32;
    let near_y = staff_y(stem.near_pos as f32);
    let from = TREMOLO_HEAD_CLEAR * scale;
    let to = if flags > 0 {
        let f = bbox(font, flag_glyph(flags, stem.dir), scale);
        // How far the flag reaches from the stem end towards the head.
        (if stem.dir == Dir::Up { f.y1 } else { -f.y0 }).max(0.0) + TREMOLO_FLAG_CLEAR * scale
    } else {
        TREMOLO_TIP_CLEAR * scale
    };
    let need = from + (b.y1 - b.y0) + to;
    if (stem.tip_y - near_y).abs() < need {
        stem.tip_y = near_y - s * need;
    }
    let centre = stem.tip_y + s * (to + (b.y1 - b.y0) / 2.0);
    TremoloLayout { strokes, x: stem.x, y: centre - (b.y0 + b.y1) / 2.0, beamed: false }
}

/// The acciaccatura slash between the flag's `graceNoteSlash` anchors (SW to NE on an up
/// flag, NW to SE on a down flag; SMuFL), as thick as the stem.
pub fn grace_slash(font: &Font, flag: u32, dir: Dir, origin: (f32, f32), scale: f32, thickness: f32) -> Option<SlashLayout> {
    let (a, b) = match dir {
        Dir::Up => (Anchor::GraceNoteSlashSW, Anchor::GraceNoteSlashNE),
        Dir::Down => (Anchor::GraceNoteSlashNW, Anchor::GraceNoteSlashSE),
    };
    let (p, q) = (font.anchor(flag, a)?, font.anchor(flag, b)?);
    Some(SlashLayout {
        x0: origin.0 + p.0 * scale,
        y0: origin.1 + p.1 * scale,
        x1: origin.0 + q.0 * scale,
        y1: origin.1 + q.1 * scale,
        thickness,
    })
}

/// Which heads (sorted from low to high) go to the other side of the stem: walking from the
/// stem base towards the tip, the second note of every second flips side, alternating in
/// clusters (Gould; Parrish and Gourlay 1987).
pub fn second_sides(pos_low_to_high: &[i32], dir: Dir) -> Vec<bool> {
    let n = pos_low_to_high.len();
    let order: Vec<usize> = match dir {
        Dir::Up => (0..n).collect(),
        Dir::Down => (0..n).rev().collect(),
    };
    let mut displaced = vec![false; n];
    let mut flip = false;
    for w in 1..order.len() {
        let (a, b) = (order[w - 1], order[w]);
        if (pos_low_to_high[a] - pos_low_to_high[b]).abs() <= 1 {
            flip = !flip;
            displaced[b] = flip;
        } else {
            flip = false;
        }
    }
    displaced
}

impl NoteLayout {
    /// Moves the whole note group horizontally.
    fn shift(&mut self, dx: f32) {
        for h in &mut self.heads {
            h.x += dx;
        }
        if let Some(s) = &mut self.stem {
            s.x += dx;
        }
        if let Some(f) = &mut self.flag {
            f.x += dx;
        }
        if let Some(s) = &mut self.slash {
            s.x0 += dx;
            s.x1 += dx;
        }
        if let Some(t) = &mut self.tremolo {
            t.x += dx;
        }
        if let Some(r) = &mut self.rest {
            r.x += dx;
        }
    }

    /// Box of the tremolo strokes, staff y (for a beamed note at their estimated height).
    pub fn tremolo_box(&self, font: &Font) -> Option<Rect> {
        self.tremolo.map(|t| bbox(font, tremolo_glyph(t.strokes), self.scale).translate(t.x, t.y))
    }

    /// Head boxes, staff y.
    pub fn head_boxes(&self) -> impl Iterator<Item = Rect> + '_ {
        self.heads.iter().map(move |h| {
            let y = staff_y(h.pos as f32);
            Rect::new(h.x, y - 0.5 * self.scale, h.x + h.width, y + 0.5 * self.scale)
        })
    }

    /// The heads' boxes from the font's glyph boxes (Emmentaler's black head is 1.09 sp tall,
    /// not 1.0): for clearances measured against ink, such as rests in voices.
    pub fn glyph_head_boxes<'a>(&'a self, font: &'a Font) -> impl Iterator<Item = Rect> + 'a {
        self.heads.iter().map(move |h| bbox(font, h.glyph, self.scale).translate(h.x, staff_y(h.pos as f32)))
    }

    fn fixed_rest_box(&self, font: &Font) -> Option<Rect> {
        self.rest.filter(|r| r.fixed).map(|r| bbox(font, r.glyph, self.scale).translate(r.x, staff_y(r.pos as f32)))
    }

    /// Box of the stem as drawn before beaming, staff y.
    pub fn stem_box(&self) -> Option<Rect> {
        self.stem.map(|s| Rect::new(s.x - s.thickness / 2.0, s.base_y.min(s.tip_y), s.x + s.thickness / 2.0, s.base_y.max(s.tip_y)))
    }

    /// The side of the stem, or of the voice for stemless chords; up for a single voice.
    pub fn side(&self) -> Dir {
        self.stem.map(|s| s.dir).or(self.voice_dir).unwrap_or(Dir::Up)
    }

    /// Both belong to one voice: one stream and one `<< \\ >>` branch.
    fn same_voice(&self, o: &NoteLayout) -> bool {
        self.voice == o.voice && self.layer == o.layer
    }

    /// Order among chords on the same stem side: single voice, then voice 1 or 2, then 3 or 4.
    fn rank(&self) -> (u8, usize) {
        (self.layer, self.voice)
    }
}

/// Voice collisions, rests, accidentals, dots, ledger lines and the extent of one staff in a
/// column.
fn arrange_staff(font: &Font, col: &mut Column, staff: usize) {
    let idx: Vec<usize> = (0..col.notes.len()).filter(|&i| col.notes[i].staff == staff).collect();
    if idx.is_empty() {
        return;
    }
    let crossed = resolve_voices(font, col, &idx);
    place_rests(font, col, &idx);
    let spans = ledger_spans(font, col, staff, &idx);
    place_accidentals(font, col, &idx, &spans, crossed);
    place_dots(font, col, &idx);
    let ledgers = shorten_ledgers(font, col, &idx, spans);
    col.ledgers.extend(ledgers);

    let mut ext = StaffExtent::default();
    for &i in &idx {
        let n = &col.notes[i];
        for b in n.glyph_head_boxes(font) {
            ext.add(b);
        }
        for a in &n.accidentals {
            ext.add(a.bounds);
        }
        for d in &n.dots {
            let y = staff_y(d.pos as f32);
            ext.add(bbox(font, AUGMENTATION_DOT, n.scale).translate(d.x, y));
        }
        if let Some(s) = n.stem_box() {
            ext.add(s);
        }
        if let Some(f) = &n.flag {
            ext.add(bbox(font, f.glyph, n.scale).translate(f.x, f.y));
        }
        if let Some(r) = &n.rest {
            ext.add(bbox(font, r.glyph, n.scale).translate(r.x, staff_y(r.pos as f32)));
        }
        if let Some(t) = n.tremolo_box(font) {
            ext.add(t);
        }
        if let Some(s) = &n.slash {
            let h = s.thickness / 2.0;
            ext.add(Rect::new(s.x0.min(s.x1) - h, s.y0.min(s.y1) - h, s.x0.max(s.x1) + h, s.y0.max(s.y1) + h));
        }
    }
    for l in col.ledgers.iter().filter(|l| l.staff == staff) {
        let y = staff_y(l.pos as f32);
        ext.add(Rect::new(l.x0, y - 0.1, l.x1, y + 0.1));
    }
    col.extents[staff] = ext;
}

// ------------------------------------------------------------------------------------------
// Arpeggios and clef changes
// ------------------------------------------------------------------------------------------

/// The wiggle segment's geometry: its box (glyph coordinates, y down) and repeat distance.
fn wiggle(font: &Font) -> (Rect, f32) {
    let b = font.bbox(WIGGLE_ARPEGGIATO_UP).unwrap_or(Rect::new(-0.132, -0.476, 1.168, 0.0));
    let repeat = font
        .anchor(WIGGLE_ARPEGGIATO_UP, Anchor::RepeatOffset)
        .map(|p| p.0)
        .filter(|&r| r > 0.1)
        .unwrap_or(WIGGLE_REPEAT);
    (b, repeat)
}

/// Segments of an arpeggio wiggle turned upright whose ink runs from `top` to `bottom` (staff
/// y, as [`place_arpeggio`] stores them): the number of segments, the y of the lowest
/// segment's origin, and the segment's box.
fn wiggle_segments(font: &Font, top: f32, bottom: f32) -> (usize, f32, Rect) {
    let (b, repeat) = wiggle(font);
    // Turned a quarter left: glyph x runs up (y' = origin - x), glyph y becomes x (x' = y).
    let seg = b.x1 - b.x0;
    let k = (((bottom - top - seg) / repeat).round().max(0.0) as usize) + 1;
    // The lowest segment's ink ends at origin - b.x0 (its glyph-left end, now at the bottom).
    (k, bottom + b.x0, b)
}

/// One arpeggio per staff in a column, for the chords there marked `\arpeggio` (two voices'
/// marks make one sign over both): whole segments from [`ARPEGGIO_BELOW`] under the lowest
/// head's centre up to at least the highest head's centre, [`ARPEGGIO_PAD`] left of everything
/// the staff has in the column.
fn place_arpeggio(font: &Font, m: &ir::Measure, col: &mut Column, staff: usize) {
    let owners: Vec<usize> = (0..col.notes.len())
        .filter(|&i| {
            let n = &col.notes[i];
            n.staff == staff
                && !n.heads.is_empty()
                && m.voices
                    .get(n.voice)
                    .and_then(|v| v.events.get(n.event))
                    .is_some_and(|e| e.marks.iter().any(|x| matches!(x, ir::Mark::Arpeggio)))
        })
        .collect();
    let Some(&first) = owners.first() else { return };
    // Head centres, highest (smallest y) and lowest.
    let (mut high, mut low) = (f32::INFINITY, f32::NEG_INFINITY);
    for &i in &owners {
        for h in &col.notes[i].heads {
            let y = staff_y(h.pos as f32);
            high = high.min(y);
            low = low.max(y);
        }
    }
    let (b, repeat) = wiggle(font);
    let origin = low + ARPEGGIO_BELOW;
    let k = (((origin - high) / repeat - 1e-3).ceil().max(1.0)) as usize;
    let y_bottom = origin - b.x0;
    let y_top = origin - (k - 1) as f32 * repeat - b.x1;
    let ext = col.extents[staff];
    let x = if ext.used { ext.left } else { 0.0 } - ARPEGGIO_PAD;
    let a = ArpeggioLayout {
        staff,
        voice: col.notes[first].voice,
        event: col.notes[first].event,
        x,
        width: b.y1 - b.y0,
        y_top,
        y_bottom,
    };
    col.extents[staff].add(a.bounds());
    col.arpeggios.push(a);
}

/// The outline of an arpeggio as a path in staff coordinates, its right edge at
/// `cx + a.x`: wiggle segments from the bottom up, each turned upright.
pub fn arpeggio_path(font: &Font, a: &ArpeggioLayout, cx: f32) -> Vec<PathCmd> {
    let (k, origin, b) = wiggle_segments(font, a.y_top, a.y_bottom);
    let (_, repeat) = wiggle(font);
    let outline = font.outline(WIGGLE_ARPEGGIATO_UP);
    let ox = cx + a.x - b.y1;
    let turn = |x: f32, y: f32, oy: f32| (ox + y, oy - x);
    let mut out = Vec::with_capacity(outline.len() * k);
    for j in 0..k {
        let oy = origin - j as f32 * repeat;
        for c in &outline {
            out.push(match *c {
                PathCmd::Move(x, y) => {
                    let p = turn(x, y, oy);
                    PathCmd::Move(p.0, p.1)
                }
                PathCmd::Line(x, y) => {
                    let p = turn(x, y, oy);
                    PathCmd::Line(p.0, p.1)
                }
                PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                    let (a1, b1) = turn(x1, y1, oy);
                    let (a2, b2) = turn(x2, y2, oy);
                    let (a3, b3) = turn(x, y, oy);
                    PathCmd::Cubic(a1, b1, a2, b2, a3, b3)
                }
                PathCmd::Close => PathCmd::Close,
            });
        }
    }
    out
}

/// Clef changes inside the measure: each stands left of the first column at or after its
/// exact written moment, including the grace phase, [`CLEF_NOTE_GAP`] left of that staff's
/// ink there; a change after the last column stands right of it.
fn place_clefs(font: &Font, m: &ir::Measure, columns: &mut [Column]) {
    for (change, ch) in m.clef_changes.iter().enumerate() {
        let staff = ch.staff;
        let (code, pos, scale) = super::spacing::clef_glyph(ch.clef, true, font);
        let b = bbox(font, code, scale);
        let y = staff_y(pos as f32);
        let (ci, x) = match columns.iter().position(|c| c.onset > ch.onset || c.onset == ch.onset && c.grace_before <= ch.grace_before) {
            Some(ci) => {
                let ext = columns[ci].extents.get(staff).copied().unwrap_or_default();
                let right = if ext.used { ext.left } else { 0.0 } - CLEF_NOTE_GAP;
                (ci, right - b.x1)
            }
            None if !columns.is_empty() => {
                let ci = columns.len() - 1;
                let ext = columns[ci].extents.get(staff).copied().unwrap_or_default();
                let left = if ext.used { ext.right } else { 0.0 } + super::spacing::CLEF_BEFORE;
                (ci, left - b.x0)
            }
            None => continue,
        };
        let col = &mut columns[ci];
        if staff >= col.extents.len() {
            continue;
        }
        let bounds = b.translate(x, y);
        col.extents[staff].add(bounds);
        col.clefs.push(ClefLayout { staff, change, glyph: code, x, y, scale, bounds });
    }
}

// ------------------------------------------------------------------------------------------
// Voices
// ------------------------------------------------------------------------------------------

/// Places the chords of different voices that start together on one staff. The first up and
/// the first down chord (by voice number) form the main pair ([`place_pair`]); every further
/// chord moves away from the placed ones, right on the up side and left on the down side,
/// until its heads and stem clear them.
/// Returns the main pair (up, down) when it is crossed and was moved apart.
fn resolve_voices(font: &Font, col: &mut Column, idx: &[usize]) -> Option<(usize, usize)> {
    let chords: Vec<usize> = idx.iter().copied().filter(|&i| !col.notes[i].heads.is_empty()).collect();
    if chords.len() < 2 {
        return None;
    }
    let mut ups: Vec<usize> = chords.iter().copied().filter(|&i| col.notes[i].side() == Dir::Up).collect();
    let mut downs: Vec<usize> = chords.iter().copied().filter(|&i| col.notes[i].side() == Dir::Down).collect();
    ups.sort_by_key(|&i| col.notes[i].rank());
    downs.sort_by_key(|&i| col.notes[i].rank());
    let mut placed: Vec<usize> = Vec::with_capacity(chords.len());
    let mut crossed = None;
    match (ups.first(), downs.first()) {
        (Some(&u), Some(&d)) => {
            if place_pair(font, col, u, d) {
                // Reserve the dotted chord's space before placing the remaining
                // voices, rests, accidentals and ledger lines.
                let extra = dot_room(font, col, idx, u, d);
                col.notes[u].shift(extra);
                crossed = Some((u, d));
            }
            placed.extend([u, d]);
        }
        (Some(&first), None) | (None, Some(&first)) => placed.push(first),
        (None, None) => return None,
    }
    let mut others: Vec<usize> = ups.iter().skip(1).chain(downs.iter().skip(1)).copied().collect();
    others.sort_by_key(|&i| col.notes[i].rank());
    for i in others {
        let sign = if col.notes[i].side() == Dir::Up { 1.0 } else { -1.0 };
        let dx = clear_offset(font, col, i, &placed, 0.0, sign);
        col.notes[i].shift(dx);
        placed.push(i);
    }
    crossed
}

/// The main pair of an up chord `u` and a down chord `d`:
/// - a third or more apart in the normal order: nothing to do;
/// - a unison at their meeting heads with the same glyph and dots: the head is shared;
/// - a second, or a unison that cannot be shared: side by side with the stems in one line,
///   the up-stem chord left (it keeps the pair's stems on one vertical), except a unison
///   whose up chord has more dots: it goes right so its dot is not read as the other's (Gould,
///   "Unisons");
/// - crossed voices (the up chord's lowest head below the down chord's highest): nothing to do
///   when they clash nowhere where they stand ([`clash`]: no heads within a second; no stem
///   reaching the other chord's heads, [`stem_meets_heads`]; no flag reaching its stem, heads
///   or flag, [`flag_meets`]), compact as one chord; else the up chord right of the
///   down chord, stems outside. Beamed chords always go apart: their stems get their length
///   from the beam later.
///
/// Returns true when it moved the up chord of crossed voices right (its signs then stand left
/// of the down chord, [`place_accidentals`]).
fn place_pair(font: &Font, col: &mut Column, u: usize, d: usize) -> bool {
    let (un, dn) = (&col.notes[u], &col.notes[d]);
    let (Some(ul), Some(dh)) = (un.heads.first(), dn.heads.last()) else { return false };
    let gap = ul.pos - dh.pos;
    if gap >= 2 || (gap == 0 && shareable(un, dn)) {
        return false;
    }
    // Crossed chords that clash nowhere where they stand (stemless, a third or more apart, or
    // stems too short to reach the other chord, and no flag reaching the other chord) stay in
    // one column, as one chord would: nothing collides, and the pair takes no extra width. A
    // beamed stem gets its length from the beam later, so beamed chords keep the shift.
    if gap < 0
        && un.beam.is_none()
        && dn.beam.is_none()
        && !clash(font, un, 0.0, dn)
        && !stem_meets_heads(font, un, dn)
        && !stem_meets_heads(font, dn, un)
        && !flag_meets(font, un, dn)
        && !flag_meets(font, dn, un)
    {
        return false;
    }
    let up_left = match gap {
        1 => true,
        0 => un.dot_count <= dn.dot_count,
        _ => false,
    };
    let normal_right = |n: &NoteLayout| n.heads.iter().filter(|h| !h.displaced).map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max);
    let normal_left = |n: &NoteLayout| n.heads.iter().filter(|h| !h.displaced).map(|h| h.x).fold(f32::INFINITY, f32::min);
    if up_left {
        // The down chord's stem (or heads) starts where the up chord's stem (or heads) ends.
        let right = un.stem_box().map_or(normal_right(un), |s| s.x1.max(normal_right(un)));
        let left = dn.stem_box().map_or(normal_left(dn), |s| s.x0.min(normal_left(dn)));
        let dx = clear_offset(font, col, d, &[u], right - left, 1.0);
        col.notes[d].shift(dx);
        false
    } else {
        let dx = clear_offset(font, col, u, &[d], normal_right(dn) - normal_left(un), 1.0);
        col.notes[u].shift(dx);
        gap < 0
    }
}

/// When only the left chord is dotted, keep its dots between the two
/// chords. If both are dotted they share a column on the right.
fn dot_room(font: &Font, col: &Column, idx: &[usize], u: usize, d: usize) -> f32 {
    let (un, dn) = (&col.notes[u], &col.notes[d]);
    let dotted = |i: usize| col.notes[i].dot_count > 0 && !col.notes[i].heads.is_empty();
    if !dotted(d) || idx.iter().any(|&i| i != d && dotted(i)) {
        return 0.0;
    }
    let dot = bbox(font, AUGMENTATION_DOT, dn.scale);
    let x0 = dn.heads.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max) + DOT_GAP * dn.scale;
    let x1 = x0 + (f32::from(dn.dot_count) - 1.0) * DOT_ADVANCE * dn.scale + dot.x1;
    let obstacles: Vec<Rect> = un.head_boxes().chain(un.stem_box()).collect();
    let meets = dot_rows(&dn.heads, dn.voice_dir == Some(Dir::Down), &[]).into_iter().any(|(_, row)| {
        let y = staff_y(row as f32);
        let r = Rect::new(x0, y + dot.y0, x1, y + dot.y1);
        obstacles.iter().any(|o| o.overlap(&r) > 0.0)
    });
    if !meets {
        return 0.0;
    }
    let left = obstacles.iter().map(|o| o.x0).fold(f32::INFINITY, f32::min);
    (x1 + DOT_GAP * dn.scale - left).max(0.0)
}

/// One unison head shared by an up and a down chord: the up chord's lowest and the down
/// chord's highest head, same position, alteration, glyph (half and quarter heads never
/// share, nor whole notes, which have no stem to tell the voices apart) and printed sign,
/// both on their normal side; and the same dots.
fn shareable(u: &NoteLayout, d: &NoteLayout) -> bool {
    let (Some(a), Some(b)) = (u.heads.first(), d.heads.last()) else { return false };
    a.pos == b.pos
        && a.alter == b.alter
        && a.glyph == b.glyph
        && a.accidental == b.accidental
        && !a.displaced
        && !b.displaced
        && (a.x - b.x).abs() < 1e-3
        && !matches!(a.glyph, NOTEHEAD_WHOLE | NOTEHEAD_DOUBLE_WHOLE)
        && u.dot_count == d.dot_count
        && u.scale == d.scale
}

/// The stem of `a` runs into the glyph box of a head of `b` where they stand. The same
/// glyph boxes in [`clash`] also protect further voices: Emmentaler's whole-note ink reaches
/// below the nominal half-space head edge, where a third voice's stem can end.
fn stem_meets_heads(font: &Font, a: &NoteLayout, b: &NoteLayout) -> bool {
    const EPS: f32 = 0.01;
    let Some(s) = a.stem_box() else { return false };
    b.glyph_head_boxes(font).any(|h| s.x1.min(h.x1) - s.x0.max(h.x0) > EPS && s.y1.min(h.y1) - s.y0.max(h.y0) > EPS)
}

/// The flag of `a` (its glyph box) runs into the stem, a head or the flag of `b` where they
/// stand: a down stem's flag reaches right, across the up stem of a crossed chord below.
fn flag_meets(font: &Font, a: &NoteLayout, b: &NoteLayout) -> bool {
    const EPS: f32 = 0.01;
    let Some(f) = &a.flag else { return false };
    let fb = bbox(font, f.glyph, a.scale).translate(f.x, f.y);
    let meets = |r: &Rect| fb.x1.min(r.x1) - fb.x0.max(r.x0) > EPS && fb.y1.min(r.y1) - fb.y0.max(r.y0) > EPS;
    b.stem_box().is_some_and(|s| meets(&s))
        || b.glyph_head_boxes(font).any(|h| meets(&h))
        || b.flag.as_ref().is_some_and(|g| meets(&bbox(font, g.glyph, b.scale).translate(g.x, g.y)))
}

/// Smallest move of note `i` from `start` in direction `sign` (+1 right, -1 left), in steps
/// of [`SHIFT_STEP`], after which it clashes with none of `others`.
fn clear_offset(font: &Font, col: &Column, i: usize, others: &[usize], start: f32, sign: f32) -> f32 {
    let mut dx = start;
    for _ in 0..SHIFT_STEPS {
        if !others.iter().any(|&j| j != i && clash(font, &col.notes[i], dx, &col.notes[j])) {
            return dx;
        }
        dx += sign * SHIFT_STEP;
    }
    dx
}

/// Whether note `a` moved by `dx` collides with note `b`: heads within a second of each
/// other overlapping horizontally, a stem through a head of the other chord, or stems on the
/// same side closer than [`SAME_STEM_GAP`]. Stem clearance uses the font's actual glyph box,
/// including ink beyond the nominal one-space head height.
fn clash(font: &Font, a: &NoteLayout, dx: f32, b: &NoteLayout) -> bool {
    const EPS: f32 = 0.01;
    let cross = |p: &Rect, q: &Rect| p.x1.min(q.x1) - p.x0.max(q.x0) > EPS && p.y1.min(q.y1) - p.y0.max(q.y0) > EPS;
    for ha in &a.heads {
        for hb in &b.heads {
            if (ha.pos - hb.pos).abs() <= 1 && (ha.x + dx + ha.width).min(hb.x + hb.width) - (ha.x + dx).max(hb.x) > EPS {
                return true;
            }
        }
    }
    if let Some(s) = a.stem_box().map(|s| s.translate(dx, 0.0)) {
        if b.glyph_head_boxes(font).any(|h| cross(&s, &h)) {
            return true;
        }
    }
    if let Some(s) = b.stem_box() {
        if a.glyph_head_boxes(font).any(|h| cross(&s, &h.translate(dx, 0.0))) {
            return true;
        }
    }
    if let (Some(sa), Some(sb), Some(ba), Some(bb)) = (a.stem, b.stem, a.stem_box(), b.stem_box()) {
        if sa.dir == sb.dir && (sa.x + dx - sb.x).abs() < SAME_STEM_GAP && ba.y1.min(bb.y1) > ba.y0.max(bb.y0) {
            return true;
        }
    }
    false
}

// ------------------------------------------------------------------------------------------
// Rests
// ------------------------------------------------------------------------------------------

/// Rests of a voice (`voice_dir` set) move in whole spaces (two steps, so whole and half
/// rests keep their line) towards their voice's side until [`REST_CLEARANCE`] separates them
/// from the heads, stems and flags of the other voices' chords in the column. Whole and half
/// rests that end up outside the staff get their ledger-line glyph.
fn place_rests(font: &Font, col: &mut Column, idx: &[usize]) {
    // A fixed rest may share its written height with a simultaneous head or another fixed
    // rest. Make room horizontally, keeping aligned chords and the specified pitch in place.
    for (rank, &i) in idx.iter().enumerate() {
        let n = &col.notes[i];
        let Some(r) = n.rest.filter(|r| r.fixed) else { continue };
        let b = bbox(font, r.glyph, n.scale).translate(r.x, staff_y(r.pos as f32));
        let mut ink = Vec::new();
        for (other_rank, &j) in idx.iter().enumerate() {
            let other = &col.notes[j];
            if n.same_voice(other) {
                continue;
            }
            ink.extend(other.glyph_head_boxes(font));
            ink.extend(other.stem_box());
            if let Some(f) = other.flag.as_ref() {
                ink.push(bbox(font, f.glyph, other.scale).translate(f.x, f.y));
            }
            if other_rank < rank {
                ink.extend(other.fixed_rest_box(font));
            }
        }
        ink.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let mut dx = 0.0;
        for o in ink {
            if b.y1 > o.y0 && o.y1 > b.y0 && b.x0 + dx < o.x1 + REST_CLEARANCE && b.x1 + dx > o.x0 - REST_CLEARANCE {
                dx = o.x1 + REST_CLEARANCE - b.x0;
            }
        }
        col.notes[i].shift(dx);
    }
    for &i in idx {
        let (Some(r), Some(dir)) = (col.notes[i].rest, col.notes[i].voice_dir) else { continue };
        if r.fixed {
            continue;
        }
        let mut obstacles: Vec<Rect> = Vec::new();
        for &j in idx {
            let o = &col.notes[j];
            if o.same_voice(&col.notes[i]) {
                continue;
            }
            obstacles.extend(o.fixed_rest_box(font));
            obstacles.extend(o.glyph_head_boxes(font));
            obstacles.extend(o.stem_box());
            if let Some(f) = &o.flag {
                obstacles.push(bbox(font, f.glyph, o.scale).translate(f.x, f.y));
            }
        }
        let b = bbox(font, r.glyph, col.notes[i].scale).translate(r.x, 0.0);
        let mut pos = r.pos;
        for _ in 0..8 {
            let y = staff_y(pos as f32);
            let hit = obstacles.iter().any(|o| {
                o.x1 > b.x0 && o.x0 < b.x1 && o.y1 + REST_CLEARANCE > y + b.y0 && o.y0 - REST_CLEARANCE < y + b.y1
            });
            if !hit {
                break;
            }
            pos += 2 * dir.sign();
        }
        if let Some(rest) = &mut col.notes[i].rest {
            rest.pos = pos;
            rest.glyph = rest_glyph_at(r.glyph, pos);
        }
    }
}

/// A whole-bar rest in a voice moves like [`place_rests`] away from every head of the other
/// voices in the measure on its staff (it is centred, so any of them may stand under it).
fn place_measure_rest(font: &Font, r: &mut MeasureRestLayout, dir: Option<Dir>, layer: u8, columns: &[Column]) {
    let Some(dir) = dir else { return };
    let heads: Vec<Rect> = columns
        .iter()
        .flat_map(|c| c.notes.iter())
        .filter(|n| n.staff == r.staff && (n.voice != r.voice || n.layer != layer))
        .flat_map(|n| n.glyph_head_boxes(font).chain(n.fixed_rest_box(font)))
        .collect();
    let b = bbox(font, r.glyph, 1.0);
    let mut pos = r.pos;
    for _ in 0..8 {
        let y = staff_y(pos as f32);
        if !heads.iter().any(|o| o.y1 + REST_CLEARANCE > y + b.y0 && o.y0 - REST_CLEARANCE < y + b.y1) {
            break;
        }
        pos += 2 * dir.sign();
    }
    r.pos = pos;
    r.glyph = rest_glyph_at(r.glyph, pos);
}

// ------------------------------------------------------------------------------------------
// Accidentals
// ------------------------------------------------------------------------------------------

/// Something a sign must keep clear of, with the air it needs.
#[derive(Debug, Clone, Copy)]
struct Obstacle {
    r: Rect,
    hpad: f32,
    vpad: f32,
}

/// One printed sign (with its parentheses) of one or more heads (a head shared by two voices
/// prints one sign for both).
struct SignShape {
    /// (note, head index in the IR chord) of every head it belongs to.
    owners: Vec<(usize, usize)>,
    pos: i32,
    y: f32,
    codes: Vec<u32>,
    /// Glyph x relative to the sign's left edge.
    xs: Vec<f32>,
    width: f32,
    /// Ink relative to (left edge, y).
    bands: Vec<Band>,
    /// Left edge of its own head.
    head_x: f32,
    /// Where its right edge may stand at most: `head_x`, or the left edge of the chord its own
    /// chord was moved right of (crossed voices).
    limit: f32,
}

impl SignShape {
    fn obstacles(&self, left: f32, scale: f32) -> impl Iterator<Item = Obstacle> + '_ {
        self.bands.iter().map(move |b| Obstacle {
            r: Rect::new(left + b.x0, self.y + b.y0, left + b.x1, self.y + b.y1),
            hpad: ACC_ACC_GAP * scale,
            vpad: ACC_ACC_VPAD * scale,
        })
    }
}

/// Left edge for the signs of one unit (one sign, or equal signs an octave apart in one
/// column): from `left`, moved left until no band touches an obstacle.
fn fit(unit: &[&SignShape], mut left: f32, obstacles: &[Obstacle]) -> f32 {
    const EPS: f32 = 1e-4;
    for _ in 0..256 {
        let mut moved = false;
        for s in unit {
            for b in &s.bands {
                let (y0, y1) = (s.y + b.y0, s.y + b.y1);
                for o in obstacles {
                    if y1 > o.r.y0 - o.vpad + EPS
                        && y0 < o.r.y1 + o.vpad - EPS
                        && left + b.x1 > o.r.x0 - o.hpad + EPS
                        && left + b.x0 < o.r.x1 + o.hpad - EPS
                    {
                        left = o.r.x0 - o.hpad - b.x1;
                        moved = true;
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }
    left
}

/// Places the accidentals of one staff in a column. Each sign's shape is its font box less
/// its SMuFL cut-outs ([`glyph_bands`]); it stands as far right as it can without touching a
/// head ([`ACC_HEAD_GAP`]), a stem or flag ([`ACC_STEM_GAP`]) or a sign placed before it
/// ([`ACC_ACC_GAP`], [`ACC_ACC_VPAD`]). Equal signs an octave apart form one unit at one x
/// (Gould). The order in which units are placed decides
/// the stack: up to [`ACC_SEARCH_LIMIT`] units every order is tried; Gould's zigzag (top,
/// bottom, second from top, second from bottom, ...) stays unless another order is narrower
/// by more than [`ACC_WIDTH_TOLERANCE`]; more units use the zigzag alone. Signs at one
/// position stand in the order of their heads, and every sign is placed ([`stack`]).
///
/// `crossed`: the up and the down chord of crossed voices moved apart ([`place_pair`]). The
/// signs of the up chord, which stands right, start left of the down chord's heads: no sign
/// stands between two heads of one moment, where the moment would read as two notes in a row.
fn place_accidentals(font: &Font, col: &mut Column, idx: &[usize], ledgers: &[(LedgerLine, f32)], crossed: Option<(usize, usize)>) {
    let mut signs: Vec<SignShape> = Vec::new();
    for &i in idx {
        let n = &col.notes[i];
        let before = match crossed {
            Some((u, d)) if u == i => col.notes[d].glyph_head_boxes(font).map(|r| r.x0).fold(f32::INFINITY, f32::min),
            _ => f32::INFINITY,
        };
        for h in &n.heads {
            let Some(acc) = h.accidental else { continue };
            // A head shared with another voice prints its sign once.
            if let Some(s) = signs.iter_mut().find(|s| {
                s.pos == h.pos
                    && (s.head_x - h.x).abs() < 1e-3
                    && s.owners.iter().any(|&(j, k)| {
                        col.notes[j].heads.iter().any(|g| g.index == k && g.accidental == Some(acc) && g.alter == h.alter)
                    })
            }) {
                s.owners.push((i, h.index));
                continue;
            }
            let scale = n.scale;
            let mut codes = Vec::new();
            if acc.cautionary {
                codes.push(ACCIDENTAL_PARENS_LEFT);
            }
            codes.push(accidental_glyph(acc.sign));
            if acc.cautionary {
                codes.push(ACCIDENTAL_PARENS_RIGHT);
            }
            let mut xs = Vec::with_capacity(codes.len());
            let mut bands = Vec::new();
            let mut x = 0.0f32;
            for &c in &codes {
                let b = bbox(font, c, scale);
                let gx = x - b.x0;
                xs.push(gx);
                bands.extend(glyph_bands(font, c, scale).into_iter().map(|b| Band { x0: b.x0 + gx, x1: b.x1 + gx, ..b }));
                x += b.x1 - b.x0;
            }
            signs.push(SignShape {
                owners: vec![(i, h.index)],
                pos: h.pos,
                y: staff_y(h.pos as f32),
                codes,
                xs,
                width: x,
                bands,
                head_x: h.x,
                limit: h.x.min(before),
            });
        }
    }
    if signs.is_empty() {
        return;
    }
    let scale = col.notes[signs[0].owners[0].0].scale;

    // Units, top first: equal signs whose positions differ by octaves share one. Signs at one
    // position (a split unison such as e-flat and e) follow their heads' order, so the sign
    // of the right head comes first and stands nearest (Gould: in the order of the heads).
    signs.sort_by(|a, b| b.pos.cmp(&a.pos).then(b.head_x.total_cmp(&a.head_x)));
    let mut unit_of: Vec<bool> = vec![false; signs.len()];
    let mut units: Vec<Vec<usize>> = Vec::new();
    for k in 0..signs.len() {
        if unit_of[k] {
            continue;
        }
        unit_of[k] = true;
        let mut members = vec![k];
        for j in k + 1..signs.len() {
            let last = signs[members[members.len() - 1]].pos;
            if !unit_of[j] && signs[j].codes == signs[k].codes && last - signs[j].pos == 7 {
                unit_of[j] = true;
                members.push(j);
            }
        }
        units.push(members);
    }

    let mut fixed: Vec<Obstacle> = Vec::new();
    for &i in idx {
        let n = &col.notes[i];
        let (hp, vp) = (ACC_HEAD_GAP * n.scale, ACC_HEAD_VPAD * n.scale);
        fixed.extend(n.glyph_head_boxes(font).map(|r| Obstacle { r, hpad: hp, vpad: vp }));
        let sp = ACC_STEM_GAP * n.scale;
        fixed.extend(n.stem_box().map(|r| Obstacle { r, hpad: sp, vpad: 0.0 }));
        if let Some(f) = &n.flag {
            fixed.push(Obstacle { r: bbox(font, f.glyph, n.scale).translate(f.x, f.y), hpad: sp, vpad: 0.0 });
        }
    }
    // Ledger lines down to what they keep next to an accidental.
    let half = font.defaults().leger_line_thickness / 2.0;
    for (l, hx) in ledgers {
        let y = staff_y(l.pos as f32);
        fixed.push(Obstacle { r: Rect::new(hx - LEDGER_MIN_OVERHANG, y - half, l.x1, y + half), hpad: LEDGER_ACC_GAP, vpad: 0.0 });
    }
    // Every sign is placed. When no order keeps the signs of one position in the order of their
    // heads (the left head's sign of a split unison tucks in nearer the heads than the right
    // one's, which another voice's head pushed further left), each sign is moved left of the
    // signs already placed for heads to its right at its position; failing that too (octave
    // units whose orders contradict each other), every sign is a unit of its own.
    let (mut lefts, ok) = stack(&signs, &units, &fixed, scale, false);
    if !ok {
        let (forced, ok) = stack(&signs, &units, &fixed, scale, true);
        lefts = forced;
        if !ok {
            units = (0..signs.len()).map(|k| vec![k]).collect();
            lefts = stack(&signs, &units, &fixed, scale, true).0;
        }
    }

    for (u, members) in units.iter().enumerate() {
        let left = lefts[u];
        for &k in members {
            let s = &signs[k];
            let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
            for &c in &s.codes {
                let b = bbox(font, c, scale);
                y0 = y0.min(b.y0);
                y1 = y1.max(b.y1);
            }
            let bounds = Rect::new(left, s.y + y0, left + s.width, s.y + y1);
            let glyphs: Vec<(u32, f32)> = s.codes.iter().zip(&s.xs).map(|(&c, &dx)| (c, left + dx)).collect();
            for &(i, head) in &s.owners {
                col.notes[i].accidentals.push(AccidentalLayout { head, pos: s.pos, glyphs: glyphs.clone(), bounds });
            }
        }
    }
}

/// The left edge of every unit of `units` (sorted top first) against the `fixed` obstacles,
/// and whether the signs of each position stand in the order of their heads
/// ([`heads_in_order`]). Up to [`ACC_SEARCH_LIMIT`] units the best order that keeps that order
/// ([`Search`]; the zigzag when none does), more units in the zigzag order. With `force`, a
/// unit starts left of the signs already placed for heads to the right of its own at its
/// position ([`order_bound`]), and single signs at one position are placed right head first,
/// so the order holds whenever no octave unit contradicts it.
fn stack(signs: &[SignShape], units: &[Vec<usize>], fixed: &[Obstacle], scale: f32, force: bool) -> (Vec<f32>, bool) {
    let start: Vec<f32> = units
        .iter()
        .map(|u| u.iter().map(|&k| signs[k].limit - signs[k].width).fold(f32::INFINITY, f32::min))
        .collect();

    // Zigzag rank of each unit (units are sorted top first).
    let nu = units.len();
    let mut zig = vec![0usize; nu];
    let (mut lo, mut hi, mut rank) = (0usize, nu, 0usize);
    while lo < hi {
        zig[lo] = rank;
        rank += 1;
        lo += 1;
        if lo < hi {
            hi -= 1;
            zig[hi] = rank;
            rank += 1;
        }
    }

    if nu <= ACC_SEARCH_LIMIT {
        let mut search = Search {
            signs,
            units,
            zig: &zig,
            start: &start,
            scale,
            force,
            obstacles: fixed.to_vec(),
            order: Vec::with_capacity(nu),
            lefts: vec![0.0; nu],
            used: vec![false; nu],
            best: None,
        };
        search.run(f32::INFINITY, 0);
        if let Some((_, _, lefts)) = search.best {
            return (lefts, true);
        }
    }
    let mut order: Vec<usize> = (0..nu).collect();
    order.sort_by_key(|&u| zig[u]);
    if force && units.iter().all(|u| u.len() == 1) {
        // The slots the zigzag gives one position go to its signs right head first.
        let mut by_pos: Vec<i32> = order.iter().map(|&u| signs[units[u][0]].pos).collect();
        by_pos.sort_unstable();
        by_pos.dedup();
        for p in by_pos {
            let slots: Vec<usize> = (0..nu).filter(|&i| signs[units[order[i]][0]].pos == p).collect();
            let mut here: Vec<usize> = slots.iter().map(|&i| order[i]).collect();
            here.sort_by(|&a, &b| signs[units[b][0]].head_x.total_cmp(&signs[units[a][0]].head_x));
            for (&i, u) in slots.iter().zip(here) {
                order[i] = u;
            }
        }
    }
    let mut obstacles = fixed.to_vec();
    let mut lefts = vec![0.0; nu];
    let mut placed = vec![false; nu];
    for u in order {
        let members: Vec<&SignShape> = units[u].iter().map(|&k| &signs[k]).collect();
        let from = if force { start[u].min(order_bound(signs, units, &placed, &lefts, u, scale)) } else { start[u] };
        let left = fit(&members, from, &obstacles);
        for s in &members {
            obstacles.extend(s.obstacles(left, scale));
        }
        lefts[u] = left;
        placed[u] = true;
    }
    let ok = heads_in_order(signs, units, &lefts);
    (lefts, ok)
}

/// Signs at one position stand in the left-to-right order of their heads.
fn heads_in_order(signs: &[SignShape], units: &[Vec<usize>], lefts: &[f32]) -> bool {
    let x = |k: usize| units.iter().position(|u| u.contains(&k)).map_or(0.0, |u| lefts[u]);
    for a in 0..signs.len() {
        for b in 0..signs.len() {
            let (sa, sb) = (&signs[a], &signs[b]);
            if sa.pos == sb.pos && sa.head_x + 1e-3 < sb.head_x && x(a) > x(b) {
                return false;
            }
        }
    }
    true
}

/// The rightmost left edge unit `u` may take so that each of its signs stands
/// [`ACC_ACC_GAP`] left of every sign already placed (`placed`, at `lefts`) for a head to the
/// right of its own at the same position.
fn order_bound(signs: &[SignShape], units: &[Vec<usize>], placed: &[bool], lefts: &[f32], u: usize, scale: f32) -> f32 {
    let mut bound = f32::INFINITY;
    for (q, members) in units.iter().enumerate().filter(|&(q, _)| placed[q] && q != u) {
        for &k in members {
            for &j in &units[u] {
                let (p, s) = (&signs[k], &signs[j]);
                if p.pos == s.pos && p.head_x > s.head_x + 1e-3 {
                    bound = bound.min(lefts[q] - s.width - ACC_ACC_GAP * scale);
                }
            }
        }
    }
    bound
}

/// Depth-first search over the placement orders of sign units, pruned by width.
struct Search<'a> {
    signs: &'a [SignShape],
    units: &'a [Vec<usize>],
    zig: &'a [usize],
    start: &'a [f32],
    scale: f32,
    /// Start each unit at its [`order_bound`].
    force: bool,
    obstacles: Vec<Obstacle>,
    order: Vec<usize>,
    lefts: Vec<f32>,
    used: Vec<bool>,
    /// (width, distance from the zigzag order, left edge per unit).
    best: Option<(f32, usize, Vec<f32>)>,
}

impl Search<'_> {
    /// `leftmost`: the leftmost sign edge placed so far; `penalty`: the distance of the order
    /// so far from the zigzag. Both only grow as units are added, so a partial order that is
    /// already too wide, or no narrower and no nearer the zigzag, is dropped.
    fn run(&mut self, leftmost: f32, penalty: usize) {
        let width = if self.order.is_empty() { f32::NEG_INFINITY } else { -leftmost };
        if let Some((bw, bp, _)) = &self.best {
            if width > bw + ACC_WIDTH_TOLERANCE || (width >= bw - ACC_WIDTH_TOLERANCE && penalty >= *bp) {
                return;
            }
        }
        if self.order.len() == self.units.len() {
            if !heads_in_order(self.signs, self.units, &self.lefts) {
                return;
            }
            let better = match &self.best {
                None => true,
                Some((bw, bp, _)) => {
                    width < bw - ACC_WIDTH_TOLERANCE
                        || (width <= bw + ACC_WIDTH_TOLERANCE && (penalty < *bp || (penalty == *bp && width < *bw)))
                }
            };
            if better {
                self.best = Some((width, penalty, self.lefts.clone()));
            }
            return;
        }
        // Zigzag order first, so the first complete order found is the conventional one.
        let mut next: Vec<usize> = (0..self.units.len()).filter(|&u| !self.used[u]).collect();
        next.sort_by_key(|&u| self.zig[u]);
        for u in next {
            let members: Vec<&SignShape> = self.units[u].iter().map(|&k| &self.signs[k]).collect();
            let from = if self.force {
                self.start[u].min(order_bound(self.signs, self.units, &self.used, &self.lefts, u, self.scale))
            } else {
                self.start[u]
            };
            let left = fit(&members, from, &self.obstacles);
            let n = self.obstacles.len();
            for s in &members {
                self.obstacles.extend(s.obstacles(left, self.scale));
            }
            self.used[u] = true;
            let step = self.zig[u].abs_diff(self.order.len());
            self.order.push(u);
            self.lefts[u] = left;
            self.run(leftmost.min(left), penalty + step);
            self.order.pop();
            self.used[u] = false;
            self.obstacles.truncate(n);
        }
    }
}

// ------------------------------------------------------------------------------------------
// Dots
// ------------------------------------------------------------------------------------------

/// The spaces of a chord's dots as (head position, dot position), one per head position: a
/// head in a space keeps its space; a head on a line takes the space above, below in a down
/// voice (Gould); a space already taken moves on by one more space in the same
/// direction. Heads are taken from the voice's side inwards. `preset` holds spaces already
/// fixed for some heads (heads shared with a voice placed before).
fn dot_rows(heads: &[HeadLayout], down: bool, preset: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut ps: Vec<i32> = heads.iter().map(|h| h.pos).collect();
    if down {
        ps.sort_unstable();
    } else {
        ps.sort_unstable_by(|a, b| b.cmp(a));
    }
    ps.dedup();
    let mut out: Vec<(i32, i32)> = preset.to_vec();
    for p in ps {
        if out.iter().any(|&(h, _)| h == p) {
            continue;
        }
        let want = if p.rem_euclid(2) == 1 { p } else if down { p - 1 } else { p + 1 };
        let step = if down { 2 } else { -2 };
        let mut s = want;
        let mut tries = 0;
        while out.iter().any(|&(_, r)| r == s) && tries < 8 {
            s += step;
            tries += 1;
        }
        if out.iter().all(|&(_, r)| r != s) {
            out.push((p, s));
        }
    }
    out
}

/// Augmentation dots of one staff in a column. A chord's dots stand in one column right of its
/// own heads (displaced ones included), moved further right past any head, stem, flag or rest
/// of the staff at the height of one of its dots, so the dot of a note beside another voice's
/// note stays next to its own head. When several chords of the
/// staff are dotted, all their dots share one column right of all of them (Gould), and a
/// space already dotted by an earlier chord (up voices first) moves the
/// later dot one more space away from the middle of its voice's side. A head shared by two
/// voices has one dot, the first voice's (one head, one dot). Rests get their dot in a
/// space right of the glyph.
fn place_dots(font: &Font, col: &mut Column, idx: &[usize]) {
    let dot = bbox(font, AUGMENTATION_DOT, 1.0);
    for &i in idx {
        let n = &col.notes[i];
        let Some(r) = n.rest.filter(|_| n.dot_count > 0) else { continue };
        let scale = n.scale;
        let b = bbox(font, r.glyph, scale);
        let x0 = r.x + b.x1 + DOT_GAP * scale;
        let down = n.voice_dir == Some(Dir::Down);
        let pos = if r.pos.rem_euclid(2) == 1 { r.pos } else { r.pos + if down { -1 } else { 1 } };
        col.notes[i].dots = (0..n.dot_count).map(|d| DotLayout { x: x0 + f32::from(d) * DOT_ADVANCE * scale, pos }).collect();
    }

    let mut chords: Vec<usize> =
        idx.iter().copied().filter(|&i| col.notes[i].dot_count > 0 && !col.notes[i].heads.is_empty()).collect();
    if chords.is_empty() {
        return;
    }
    chords.sort_by_key(|&i| (col.notes[i].voice_dir == Some(Dir::Down), col.notes[i].rank()));
    let shared_column = chords.len() > 1;

    // Rows: (head position, dot position, drawn) per chord.
    let mut rows: Vec<Vec<(i32, i32, bool)>> = Vec::with_capacity(chords.len());
    for (k, &i) in chords.iter().enumerate() {
        let n = &col.notes[i];
        let down = n.voice_dir == Some(Dir::Down);
        // Heads shared with a chord placed before keep that chord's dot.
        let mut preset: Vec<(i32, i32)> = Vec::new();
        for (m, &j) in chords[..k].iter().enumerate() {
            for &(hp, row, _) in &rows[m] {
                let shared = n.heads.iter().any(|h| {
                    h.pos == hp && col.notes[j].heads.iter().any(|g| g.pos == hp && (g.x - h.x).abs() < 1e-3 && g.glyph == h.glyph)
                });
                if shared && !preset.iter().any(|p| p.0 == hp) {
                    preset.push((hp, row));
                }
            }
        }
        let mut own: Vec<(i32, i32, bool)> =
            dot_rows(&n.heads, down, &preset).into_iter().map(|(hp, row)| (hp, row, !preset.contains(&(hp, row)))).collect();
        if shared_column {
            let taken = |row: i32, own: &[(i32, i32, bool)], me: usize| {
                rows.iter().flatten().any(|&(_, r, _)| r == row) || own.iter().enumerate().any(|(q, &(_, r, _))| q != me && r == row)
            };
            for q in 0..own.len() {
                if !own[q].2 {
                    continue;
                }
                let step = if down { -2 } else { 2 };
                let mut tries = 0;
                while taken(own[q].1, &own, q) && tries < 8 {
                    own[q].1 += step;
                    tries += 1;
                }
            }
        }
        rows.push(own);
    }

    // x: past every obstacle at the height of a dot, per chord or for the shared column.
    let start = |i: usize| -> f32 {
        let n = &col.notes[i];
        n.heads.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max) + DOT_GAP * n.scale
    };
    let clear = |members: &[usize], mut x0: f32| -> f32 {
        let mut obstacles: Vec<Rect> = Vec::new();
        for &j in idx {
            let o = &col.notes[j];
            if let Some(f) = &o.flag {
                obstacles.push(bbox(font, f.glyph, o.scale).translate(f.x, f.y));
            }
            if members.contains(&j) {
                continue;
            }
            obstacles.extend(o.head_boxes());
            obstacles.extend(o.stem_box());
            if let Some(r) = &o.rest {
                obstacles.push(bbox(font, r.glyph, o.scale).translate(r.x, staff_y(r.pos as f32)));
            }
        }
        for _ in 0..16 {
            let mut moved = false;
            for (k, &i) in chords.iter().enumerate() {
                if !members.contains(&i) {
                    continue;
                }
                let n = &col.notes[i];
                let x1 = |x0: f32| x0 + (f32::from(n.dot_count) - 1.0) * DOT_ADVANCE * n.scale + dot.x1 * n.scale;
                for &(_, row, drawn) in &rows[k] {
                    if !drawn {
                        continue;
                    }
                    let y = staff_y(row as f32);
                    let d = Rect::new(x0, y + dot.y0 * n.scale, x1(x0), y + dot.y1 * n.scale);
                    for o in &obstacles {
                        if o.overlap(&d) > 0.0 {
                            x0 = o.x1 + DOT_GAP * n.scale;
                            moved = true;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
        x0
    };
    let xs: Vec<f32> = if shared_column {
        let x = clear(&chords, chords.iter().map(|&i| start(i)).fold(f32::NEG_INFINITY, f32::max));
        vec![x; chords.len()]
    } else {
        chords.iter().map(|&i| clear(&[i], start(i))).collect()
    };
    for (k, &i) in chords.iter().enumerate() {
        let n = &col.notes[i];
        let (count, scale, x0) = (n.dot_count, n.scale, xs[k]);
        let dots: Vec<DotLayout> = rows[k]
            .iter()
            .filter(|r| r.2)
            .flat_map(|&(_, row, _)| (0..count).map(move |d| DotLayout { x: x0 + f32::from(d) * DOT_ADVANCE * scale, pos: row }))
            .collect();
        col.notes[i].dots = dots;
    }
}

// ------------------------------------------------------------------------------------------
// Ledger lines
// ------------------------------------------------------------------------------------------

/// Ledger lines of one staff in a column, merged over all voices: every line between the
/// staff and a head outside it, as wide as the heads it serves plus the font's
/// `legerLineExtension` on each side; with the left edge of the leftmost head it serves.
fn ledger_spans(font: &Font, col: &Column, staff: usize, idx: &[usize]) -> Vec<(LedgerLine, f32)> {
    let ext = font.defaults().leger_line_extension;
    let mut lines: Vec<(LedgerLine, f32)> = Vec::new();
    for &i in idx {
        let n = &col.notes[i];
        for h in &n.heads {
            let e = ext * n.scale;
            let range: Vec<i32> = if h.pos >= 6 {
                (6..=h.pos).step_by(2).collect()
            } else if h.pos <= -6 {
                (h.pos..=-6).filter(|p| p.rem_euclid(2) == 0).collect()
            } else {
                Vec::new()
            };
            for p in range {
                let (x0, x1) = (h.x - e, h.x + h.width + e);
                match lines.iter_mut().find(|(l, _)| l.pos == p) {
                    Some((l, hx)) => {
                        l.x0 = l.x0.min(x0);
                        l.x1 = l.x1.max(x1);
                        *hx = hx.min(h.x);
                    }
                    None => lines.push((LedgerLine { staff, pos: p, x0, x1 }, h.x)),
                }
            }
        }
    }
    lines
}

/// The ledger lines shortened on the left where an accidental's ink (its cut-out shape, not
/// its box) reaches their height, to [`LEDGER_ACC_GAP`] from it; the accidentals were placed
/// so that at least [`LEDGER_MIN_OVERHANG`] remains.
fn shorten_ledgers(font: &Font, col: &Column, idx: &[usize], mut lines: Vec<(LedgerLine, f32)>) -> Vec<LedgerLine> {
    if lines.is_empty() {
        return Vec::new();
    }
    let half = font.defaults().leger_line_thickness / 2.0;
    let mut ink: Vec<Band> = Vec::new();
    for &i in idx {
        let n = &col.notes[i];
        for a in &n.accidentals {
            let y = staff_y(a.pos as f32);
            for &(code, gx) in &a.glyphs {
                ink.extend(
                    glyph_bands(font, code, n.scale)
                        .into_iter()
                        .map(|b| Band { x0: b.x0 + gx, x1: b.x1 + gx, y0: b.y0 + y, y1: b.y1 + y }),
                );
            }
        }
    }
    for (l, hx) in &mut lines {
        let y = staff_y(l.pos as f32);
        for b in &ink {
            if b.y0 < y + half && b.y1 > y - half && b.x1 + LEDGER_ACC_GAP > l.x0 && b.x0 < l.x1 {
                l.x0 = (b.x1 + LEDGER_ACC_GAP).min(*hx - LEDGER_MIN_OVERHANG);
            }
        }
    }
    let mut out: Vec<LedgerLine> = lines.into_iter().map(|(l, _)| l).collect();
    out.sort_by_key(|l| l.pos);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::bravura;

    #[test]
    fn grace_columns_count_back_from_the_main_note() {
        let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n\
                   m.1 = { \\grace { c''16 d''16 e''16 } f''4 << { \\grace { a'16 } g'2 } \\\\ { \\grace { c'16 d'16 } e'2 } >> \\grace { b'16 } c''4 }\n\
                   m = { \\clef treble \\key c \\major \\time 4/4 \\m.1 | \\bar \"|.\" }\n\
                   \\score { \\new Staff \\m \\layout {} }\n";
        let (piece, _) = crate::front::build(src).unwrap();
        let notated = crate::notation::notate(&piece);
        let mc = measure_columns(&piece, 0, &notated.measures[0], bravura());
        // Three graces before f'', one before g' (branch 1), two before e' (branch 2), one before c''.
        for (ei, g) in [3, 2, 1, 0, 1, 0, 2, 1, 0, 1, 0].into_iter().enumerate() {
            let col = mc.columns.iter().find(|c| c.notes.iter().any(|n| n.voice == 0 && n.event == ei)).unwrap();
            assert_eq!(col.grace, g, "event {ei}");
        }
    }

    #[test]
    fn seconds_alternate_from_the_stem_base() {
        // c d e with stem up: c left, d right, e left.
        assert_eq!(second_sides(&[-6, -5, -4], Dir::Up), vec![false, true, false]);
        // the same with stem down: walk from e: e normal, d displaced (left), c normal.
        assert_eq!(second_sides(&[-6, -5, -4], Dir::Down), vec![false, true, false]);
        // a single second, stem down: the lower note goes left.
        assert_eq!(second_sides(&[2, 3], Dir::Down), vec![true, false]);
        // stem up: the upper note goes right.
        assert_eq!(second_sides(&[2, 3], Dir::Up), vec![false, true]);
        // thirds stay together.
        assert_eq!(second_sides(&[0, 2, 4], Dir::Up), vec![false; 3]);
    }

    #[test]
    fn cut_outs_carve_the_flat() {
        let f = bravura();
        let bands = glyph_bands(f, ACCIDENTAL_FLAT, 1.0);
        let b = bbox(f, ACCIDENTAL_FLAT, 1.0);
        // Above the bowl only the stem is left (cutOutNE x = 0.252).
        let top = bands.iter().find(|x| (x.y0 - b.y0).abs() < 1e-4).unwrap();
        assert!((top.x1 - 0.252).abs() < 1e-3, "{top:?}");
        // The bands cover the box height without gaps.
        let h: f32 = bands.iter().map(|x| x.y1 - x.y0).sum();
        assert!((h - (b.y1 - b.y0)).abs() < 1e-3);
        // A double sharp has no cut-outs: one band, the box.
        assert_eq!(glyph_bands(f, ACCIDENTAL_DOUBLE_SHARP, 1.0).len(), 1);
    }

    #[test]
    fn dot_rows_avoid_each_other() {
        let h = |pos: i32| HeadLayout {
            index: 0,
            pos,
            x: 0.0,
            glyph: NOTEHEAD_BLACK,
            width: 1.18,
            displaced: false,
            accidental: None,
            alter: 0,
        };
        // A cluster on line, space, line: dots above, in, and below.
        let rows = dot_rows(&[h(0), h(1), h(2)], false, &[]);
        let mut r: Vec<i32> = rows.iter().map(|x| x.1).collect();
        r.sort_unstable();
        assert_eq!(r, vec![-1, 1, 3]);
        // A line note in a down voice: below.
        assert_eq!(dot_rows(&[h(-2)], true, &[]), vec![(-2, -3)]);
    }

    #[test]
    fn rest_ledger_glyphs_outside_the_staff() {
        assert_eq!(rest_glyph_at(REST_WHOLE, 4), REST_WHOLE);
        assert_eq!(rest_glyph_at(REST_WHOLE, 6), REST_WHOLE_LEGER);
        assert_eq!(rest_glyph_at(REST_HALF, -6), REST_HALF_LEGER);
        assert_eq!(rest_glyph_at(REST_QUARTER, 8), REST_QUARTER);
        // The code points are SMuFL's: the outlines have the metadata's boxes.
        let f = bravura();
        let b = f.bbox(REST_WHOLE_LEGER).unwrap();
        assert!((b.x0 + 0.468).abs() < 0.01 && (b.x1 - 1.596).abs() < 0.01, "{b:?}");
        let b = f.bbox(REST_HALF_LEGER).unwrap();
        assert!((b.x0 + 0.468).abs() < 0.01 && (b.y0 + 0.568).abs() < 0.01, "{b:?}");
    }
}
