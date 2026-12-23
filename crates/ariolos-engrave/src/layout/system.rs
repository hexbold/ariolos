//! Draws one system: staff lines, prefatory items, notes, beams, ties, bar lines, braces;
//! places the staves vertically.
//!
//! Horizontal: the line-start header, then per measure its changes (after the bar line),
//! its body at the line's force ([`super::spacing::MeasureSpacing::positions`]), the clef
//! change of the next measure (before the bar line) and the bar line; at the end of the line
//! the courtesy items of the next line's first measure.
//!
//! Vertical: every staff is drawn in its own coordinates first; a skyline per staff (top and
//! bottom ink per eighth of a space of x, every shape by its true extent: [`Skyline`]) gives
//! the distance to the next staff: at least [`MIN_STAFF_DISTANCE`] between top lines inside a
//! group and between ungrouped staves, [`GROUP_STAFF_DISTANCE`] after the last staff of a group
//! (an orchestral score's families stand apart), and [`STAFF_PADDING`] between the ink of
//! neighbouring staves. Each gap has its stretchability ([`staff_gap`]) for a page that spreads
//! its staves. The system's own skyline goes to page breaking for the distance between systems.
//!
//! Notes: heads, stems, flags and beams as the columns and [`super::beams`] place them; clef
//! changes and arpeggios of each column; tremolo strokes (on a beamed stem between head and
//! beam, the beam moved out to make room); two-note tremolos (`draw_tremolo_pair`); the slash
//! through the first stem of a beamed acciaccatura (`beamed_slash`).
//!
//! System start (system bar, braces, brackets, instrument and group names): [`super::labels`],
//! the long names on the first system, the short ones after.
//!
//! Shown staves ([`super::visibility`]): a system with resting staves hidden draws every staff as
//! usual, then keeps only the items of the staves it shows (a resting staff has only rests, staff
//! and bar lines, clefs, keys and times) and stacks those: distances between neighbouring shown
//! staves ([`staff_gap_between`]), what stands above the top staff (tempo, rehearsal marks,
//! voltas, the bar number) on the top shown staff ([`Context::top`]), brackets over their shown
//! staves. Spacing and the names' room stay the piece's, so the cheapest line breaks stay; the
//! paged view's choice of one or two lines fewer to save a page (`paged_systems`) sees the shorter
//! systems, so the breaks it takes, and the pages, may change.
//!
//! Every item that belongs to a note or rest carries its element and its staff. Arpeggios and
//! tremolo strokes have the role `Other` until the scene has roles of their own. Every item
//! carries its address ([`crate::scene::Addr`]): notes and their heads, ties, beams and marks
//! from the event table, clef, key, time and bar lines from their measure (a clef or key at a
//! line start that repeats an earlier change is derived from that change, courtesy changes at a
//! line end from the change they announce), repeat signs from their repeat, staff lines and
//! ledger lines derived from their staff and note.

use std::collections::HashMap;

use crate::dump::item_bounds;
use crate::font::Font;
use crate::ir::{BarLine, GraceKind, GroupKind, Mark, Piece};
use crate::notation::{Dir, Notated};
use crate::scene::{Addr, EventPart, Item, MeasurePart, NamePart, PathCmd, Rect, RepeatPart, Role, Shape, System, Target, TextAnchor, TextStyle};
use crate::smufl::*;

use super::beams::{self, BeamNote, Segment};
use super::breaking::Line;
use super::columns::{self, MeasureColumns, NoteLayout};
use super::spacing::{bar_pieces, bar_width, BarPiece, MeasureSpacing, PrefItems, Prefatory};
use super::ties::{self, NoteRef, TieLink};
use super::view::{MeasurePlace, PlacedNote, SystemView};
use super::labels::Labels;
use super::visibility::Visibility;
use super::{lyrics, marks, slurs, tuplets, voltas};
use super::{staff_y, ElementTable, EventTable};

/// Least distance between the top lines of neighbouring staves inside a group or between
/// ungrouped staves: 5 sp of white between the staves' lines, more where the notes or marks
/// between the staves need it (skylines). The distances, least distances, padding and stretch
/// values of this block are LilyPond's `StaffGrouper` defaults (`staff-staff-spacing` 9, least
/// 7, padding 1, stretchability 5; `staffgroup-staff-spacing` 10.5, least 8, padding 1,
/// stretchability 9).
pub const MIN_STAFF_DISTANCE: f32 = 9.0;
/// Least distance from the last staff of a group (staff group, choir, piano) to the next
/// staff, so families read as blocks: more space between instrument families than within
/// them.
pub const GROUP_STAFF_DISTANCE: f32 = 10.5;
/// How much of a page's spare height a gap between staves takes, per unit of the page's force
/// ([`super::pages`]): 5 inside a group, 9 after a group's last staff and between ungrouped
/// staves, so a spread page opens the gaps between families most and the families stay
/// blocks.
pub const IN_GROUP_STRETCH: f32 = 5.0;
pub const OPEN_STRETCH: f32 = 9.0;
/// Least white space between the ink of two staves, so nothing of one staff touches the
/// other's.
pub const STAFF_PADDING: f32 = 1.0;
/// How far a mark outside a staff (articulation, dynamic, hairpin, text) reaches sideways when the
/// marks under one staff are held against the marks over the next ([`mark_skyline`]): marks
/// nearer than twice this in x count as standing at the same x.
pub const MARK_REACH: f32 = 0.25;
/// Least distance between top lines a system squeezed to fit its page keeps inside a group, and
/// after a group's last staff or between ungrouped staves ([`SystemBlock::squeeze`]): 7 and 8,
/// below the plain [`MIN_STAFF_DISTANCE`] and [`GROUP_STAFF_DISTANCE`] where the ink leaves
/// room, so a tall system can fit its page before anything collides, with a family still a
/// space closer than the gap after it.
pub const SQUEEZED_STAFF_DISTANCE: f32 = 7.0;
pub const SQUEEZED_GROUP_DISTANCE: f32 = 8.0;
/// Least distance between top lines when even the ink's least distances do not fit the page:
/// one space of white between the staves' lines, so the lines of two staves never merge, and
/// [`OVERFULL_PADDING`] between their ink, so no mark lies on the next staff's; reported as a
/// warning ([`crate::scene::Engraving::warnings`]). What the page still lacks makes it longer
/// ([`super::pages::paginate`]).
pub const OVERFULL_STAFF_DISTANCE: f32 = 5.0;
/// [`STAFF_PADDING`] on such a page: the white a mark keeps from its own note's ink.
pub const OVERFULL_PADDING: f32 = 0.2;
/// White between the end of a tie and the accidental of the note it ends on.
pub const TIE_ACCIDENTAL_GAP: f32 = 0.15;
/// White between a continuing spanner and the system's last bar line.
pub(super) const LINE_END_GAP: f32 = 0.15;
/// Size of bar numbers: the text size two steps smaller (2.2 * 2^(-2/6), 8.7 pt at a 20 pt
/// staff), small, as a bar number is a reference and no instruction; the step is LilyPond's
/// default for bar numbers (`BarNumber.font-size` -2).
pub const BAR_NUMBER_SIZE: f32 = 1.75;
/// White between a bar number and the bracket tip under it.
pub const BAR_NUMBER_CLEARANCE: f32 = 0.25;

/// Everything a system needs, shared by all systems of a piece.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub piece: &'a Piece,
    pub notated: &'a Notated,
    pub font: &'a Font,
    pub cols: &'a [MeasureColumns],
    pub spacing: &'a [MeasureSpacing],
    /// Columns and spacing of a measure that starts a line, where they differ from `cols`
    /// and `spacing` (an accidental printed again on a tied note,
    /// [`columns::line_start_notation`]); same columns, onsets and rests.
    pub cols_start: &'a [Option<MeasureColumns>],
    pub spacing_start: &'a [Option<MeasureSpacing>],
    /// The first measure of the system being drawn, whose line-start variants apply
    /// ([`Context::columns`]); `None` outside [`draw`].
    pub line_first: Option<usize>,
    /// The top staff the system being drawn shows: what stands above the system (tempo,
    /// rehearsal marks, voltas, the bar number) goes there. 0 outside [`draw`] and whenever
    /// staff 0 is shown.
    pub top: usize,
    /// The bottom staff the system being drawn shows: what stands below the system (`\jump`,
    /// `\fine`) goes there. The last staff outside [`draw`].
    pub bottom: usize,
    /// Which staves each system shows.
    pub visibility: &'a Visibility,
    pub pref: &'a [Prefatory],
    pub elements: &'a ElementTable,
    /// Element of every event, spacers included: what addresses refer to.
    pub events: &'a EventTable,
    pub ties: &'a [TieLink],
    pub glissandi: &'a [super::glissandi::Link],
    /// Octave brackets prepared once, including the note bounds of each written span.
    pub ottavas: &'a [super::ottavas::PreparedSpan],
    /// Hairpins and spelled-out crescendos paired with their ends ([`super::marks::spanners`]).
    pub spanners: &'a [super::marks::Spanner],
    /// Paired trill spans, independent of the dynamics lane.
    pub trills: &'a [super::trills::Trill],
    /// System start of the first system (long names) and of the others (short names).
    pub labels: [&'a Labels; 2],
}

impl<'a> Context<'a> {
    /// The columns of measure `k` as drawn in this system.
    pub fn columns(&self, k: usize) -> &'a MeasureColumns {
        match self.cols_start.get(k) {
            Some(Some(c)) if self.line_first == Some(k) => c,
            _ => &self.cols[k],
        }
    }

    /// The spacing of measure `k` as drawn in this system.
    pub fn measure_spacing(&self, k: usize) -> &'a MeasureSpacing {
        match self.spacing_start.get(k) {
            Some(Some(s)) if self.line_first == Some(k) => s,
            _ => &self.spacing[k],
        }
    }

    /// The bar line after measure `k` as drawn in the system `first..=last`: at the end of a
    /// line that another follows, without its repeat start.
    pub fn bar_after(&self, k: usize, last: usize) -> BarLine {
        let kind = self.piece.measures[k].bar_end;
        if k == last && k + 1 < self.cols.len() {
            kind.line_end()
        } else {
            kind
        }
    }

    /// The element of event `(measure, measure voice, event)`, spacers included.
    pub fn event_element(&self, measure: usize, voice: usize, event: usize) -> Option<u32> {
        self.events.get(measure)?.get(voice)?.get(event).copied()
    }

    /// The address of a part of event `(measure, measure voice, event)`.
    pub fn event_addr(&self, measure: usize, voice: usize, event: usize, part: EventPart) -> Addr {
        match self.event_element(measure, voice, event) {
            Some(element) => Addr::of(Target::Event { element, part }),
            None => Addr::NONE,
        }
    }

    /// The address of the first mark of an event that `is` accepts (the event itself when it
    /// has none).
    pub fn mark_addr(&self, measure: usize, voice: usize, event: usize, is: impl Fn(&Mark) -> bool) -> Addr {
        let k = self
            .piece
            .measures
            .get(measure)
            .and_then(|m| m.voices.get(voice))
            .and_then(|v| v.events.get(event))
            .and_then(|e| e.marks.iter().position(is));
        let part = k.map_or(EventPart::Whole, |k| EventPart::Mark(k as u16));
        self.event_addr(measure, voice, event, part)
    }

    /// A part of measure `k` (by its bar label).
    pub fn measure_target(&self, k: usize, part: MeasurePart) -> Target {
        let label = self.piece.measures.get(k).map_or(k as u32, |m| m.label);
        Target::Measure { label, part }
    }
}

/// The clef change that set the clef staff `s` has at the start of measure `k`: at the start of
/// `k` itself or of an earlier measure, or inside an earlier measure (the latest of these); the
/// first measure's clef when none is marked.
pub fn clef_owner(piece: &Piece, k: usize, s: usize) -> (usize, MeasurePart) {
    let staff = s as u16;
    for j in (0..=k.min(piece.measures.len().saturating_sub(1))).rev() {
        let m = &piece.measures[j];
        if j < k {
            if let Some(c) = m.clef_changes.iter().rposition(|c| c.staff == s) {
                return (j, MeasurePart::ClefChange { staff, change: c as u16 });
            }
        }
        if m.staves.get(s).is_some_and(|a| a.clef_change) {
            return (j, MeasurePart::Clef(staff));
        }
    }
    (0, MeasurePart::Clef(staff))
}

/// The key change in effect for staff `s` at the start of measure `k` (see [`clef_owner`]).
pub fn key_owner(piece: &Piece, k: usize, s: usize) -> usize {
    (0..=k.min(piece.measures.len().saturating_sub(1)))
        .rev()
        .find(|&j| piece.measures[j].staves.get(s).is_some_and(|a| a.key_change))
        .unwrap_or(0)
}

/// The time signature change in effect at the start of measure `k`.
pub fn time_owner(piece: &Piece, k: usize) -> usize {
    (0..=k.min(piece.measures.len().saturating_sub(1))).rev().find(|&j| piece.measures[j].time_change).unwrap_or(0)
}

/// The repeat whose `:|.` sign ends measure `k`: the end of a repeat without endings, of an
/// ending that another follows, or of a lone ending.
pub fn repeat_end_at(piece: &Piece, k: usize) -> Option<Target> {
    piece.repeats.iter().enumerate().find_map(|(r, rep)| {
        let repeat = r as u16;
        if rep.endings.is_empty() {
            return (rep.body_last == k).then_some(Target::Repeat { repeat, part: RepeatPart::End });
        }
        let n = rep.endings.len();
        rep.endings[..n.saturating_sub(1).max(1)]
            .iter()
            .position(|e| e.last == k)
            .map(|j| Target::Repeat { repeat, part: RepeatPart::EndingEnd(j as u16) })
    })
}

/// The repeat that starts with measure `k` (its `.|:` sign).
pub fn repeat_start_at(piece: &Piece, k: usize) -> Option<Target> {
    piece.repeats.iter().position(|r| r.first == k).map(|r| Target::Repeat { repeat: r as u16, part: RepeatPart::Start })
}

/// Addresses of the left and right part of the bar line `kind` drawn after measure `k`: a
/// plain bar line is the measure's `/bar`; a repeat sign belongs to its repeat, `:|.|:` its
/// left part to the repeat that ends, its right part to the one that starts.
pub fn bar_addrs(ctx: &Context, k: usize, kind: BarLine) -> [Addr; 2] {
    let piece = ctx.piece;
    let plain = Addr::of(ctx.measure_target(k, MeasurePart::Bar));
    let end = || repeat_end_at(piece, k).map_or(plain, Addr::of);
    let start = || repeat_start_at(piece, k + 1).map_or(plain, Addr::of);
    match kind {
        BarLine::Single | BarLine::Double | BarLine::Final => [plain, plain],
        BarLine::RepeatEnd => [end(); 2],
        BarLine::RepeatStart => [start(); 2],
        BarLine::RepeatBoth => [end(), start()],
    }
}

/// The address of piece `i` of `n` of a bar line ([`bar_pieces`]): the left half (with the
/// middle) takes `addrs[0]`.
fn piece_addr(addrs: &[Addr; 2], i: usize, n: usize) -> Addr {
    if 2 * i < n {
        addrs[0]
    } else {
        addrs[1]
    }
}

/// Where a measure's prefatory items stand ([`Prefatory`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrefPlace {
    LineStart,
    MidBefore,
    MidAfter,
    LineEndBefore,
    LineEndAfter,
}

/// The address of a prefatory item of measure `k` with role `role` on staff `s`.
fn pref_addr(ctx: &Context, k: usize, place: PrefPlace, role: Role, s: usize) -> Addr {
    let piece = ctx.piece;
    let staff = s as u16;
    let courtesy = matches!(place, PrefPlace::LineEndBefore | PrefPlace::LineEndAfter);
    let at = |j: usize, part: MeasurePart, derived: bool| {
        let t = ctx.measure_target(j, part);
        if derived {
            Addr::derived(t)
        } else {
            Addr::of(t)
        }
    };
    match (role, place) {
        (Role::Clef, PrefPlace::LineStart) => {
            let (j, part) = clef_owner(piece, k, s);
            at(j, part, !(j == k && matches!(part, MeasurePart::Clef(_))))
        }
        (Role::KeySignature, PrefPlace::LineStart) => {
            let j = key_owner(piece, k, s);
            at(j, MeasurePart::Key(staff), j != k)
        }
        (Role::TimeSignature, PrefPlace::LineStart) => {
            let j = time_owner(piece, k);
            at(j, MeasurePart::Time, j != k)
        }
        (Role::Clef, _) => at(k, MeasurePart::Clef(staff), courtesy),
        (Role::KeySignature, _) => at(k, MeasurePart::Key(staff), courtesy),
        (Role::TimeSignature, _) => at(k, MeasurePart::Time, courtesy),
        _ => Addr::derived(ctx.measure_target(k, MeasurePart::Whole)),
    }
}

/// The least distance from staff `s`'s top line to the next staff's, and the gap's
/// stretchability ([`staff_gap_between`] `s` and `s + 1`).
pub fn staff_gap(piece: &Piece, s: usize) -> (f32, f32) {
    staff_gap_between(piece, s, s + 1)
}

/// The least distance from staff `a`'s top line to that of staff `b` below it, the next staff
/// the system shows, and the gap's stretchability: [`MIN_STAFF_DISTANCE`] and
/// [`IN_GROUP_STRETCH`] when the innermost group holding `a` also holds `b`;
/// [`GROUP_STAFF_DISTANCE`] and [`OPEN_STRETCH`] when `b` is beyond it; [`MIN_STAFF_DISTANCE`]
/// and [`OPEN_STRETCH`] below an ungrouped staff.
pub fn staff_gap_between(piece: &Piece, a: usize, b: usize) -> (f32, f32) {
    let holding = piece.groups.iter().filter(|g| g.first <= a && a <= g.last);
    match holding.min_by_key(|g| g.last - g.first) {
        Some(g) if b <= g.last => (MIN_STAFF_DISTANCE, IN_GROUP_STRETCH),
        Some(_) => (GROUP_STAFF_DISTANCE, OPEN_STRETCH),
        None => (MIN_STAFF_DISTANCE, OPEN_STRETCH),
    }
}

/// The least distance from staff `s`'s top line to the next one's on a squeezed system, ink
/// aside ([`squeezed_gap_between`] `s` and `s + 1`).
pub fn squeezed_gap(piece: &Piece, s: usize) -> f32 {
    squeezed_gap_between(piece, s, s + 1)
}

/// The least distance from staff `a`'s top line to that of the next shown staff `b` on a
/// squeezed system, ink aside: [`SQUEEZED_STAFF_DISTANCE`] inside a group, else
/// [`SQUEEZED_GROUP_DISTANCE`].
pub fn squeezed_gap_between(piece: &Piece, a: usize, b: usize) -> f32 {
    if staff_gap_between(piece, a, b).0 == MIN_STAFF_DISTANCE && piece.groups.iter().any(|g| g.first <= a && b <= g.last) {
        SQUEEZED_STAFF_DISTANCE
    } else {
        SQUEEZED_GROUP_DISTANCE
    }
}

/// Shrinks `gaps` by `need` in all, taking the same amount from each until a gap reaches its
/// floor (`floors`), the rest from the others (water filling); what could not be taken.
fn squeeze_gaps(gaps: &mut [f32], floors: &[f32], need: f32) -> f32 {
    let mut need = need.max(0.0);
    for _ in 0..gaps.len() + 1 {
        let open: Vec<usize> = (0..gaps.len()).filter(|&i| gaps[i] > floors[i] + 1e-5).collect();
        if need <= 1e-5 || open.is_empty() {
            break;
        }
        let share = need / open.len() as f32;
        for i in open {
            let take = share.min(gaps[i] - floors[i]);
            gaps[i] -= take;
            need -= take;
        }
    }
    need.max(0.0)
}

/// A drawn system with its vertical extent, before it is placed on a page.
#[derive(Debug, Clone)]
pub struct SystemBlock<'a> {
    /// Origin (0, 0); [`super::pages`] places it.
    pub system: System,
    /// Ink above the first staff's top line (>= 0).
    pub above: f32,
    /// Lowest ink below the first staff's top line.
    pub below: f32,
    /// The last staff's bottom line below the first staff's top line.
    pub lines_bottom: f32,
    /// Right end of the staff lines.
    pub width: f32,
    /// Room the names take left of the staff start ([`Labels::width`]); 0 without names.
    pub label_width: f32,
    /// How much closer than their least distances the staves were squeezed to fit a page
    /// ([`SystemBlock::squeeze`]): 0 when they keep them. It takes only the white between
    /// their ink.
    pub overfull: f32,
    /// Bar labels of the first and the last measure.
    pub labels: (u32, u32),
    /// Skyline of the whole system (system coordinates): page breaking lets the next
    /// system's high notes come under this one's low notes where they leave room.
    pub sky: Skyline,
    /// The unstacked staves, for [`SystemBlock::restack`].
    stack: Stack<'a>,
}

/// A bar line of the system: x of its left edge, its kind, the addresses of its left and
/// right part ([`bar_addrs`]).
type BarAt = (f32, BarLine, [Addr; 2]);

/// A shape that reaches from one staff to the next (after a `\change Staff`): the staves get
/// their places last, and move apart or closer with the page, so such a shape is drawn for
/// staves [`MIN_STAFF_DISTANCE`] apart and follows them ([`Across::at`]), or, a slur, fitted
/// once their distance is known.
#[derive(Debug, Clone)]
enum Across {
    Shape {
        /// In the coordinates of the upper staff.
        item: Item,
        /// The two staves by staff number.
        upper: usize,
        lower: usize,
        /// How far each point of the shape follows the lower staff: 0 stays with the upper one,
        /// 1 goes with the lower one.
        follow: Vec<f32>,
    },
    Slur(slurs::cross::CrossSlur),
}

impl Across {
    fn staves(&self) -> (usize, usize) {
        match self {
            Across::Shape { upper, lower, .. } => (*upper, *lower),
            Across::Slur(s) => (s.upper, s.lower),
        }
    }

    /// Whether `it` only kept room in its staff for this shape: a stem's least length, a slur's
    /// parts.
    fn stands_in(&self, it: &Item) -> bool {
        let of = match self {
            Across::Shape { item, .. } => item,
            Across::Slur(s) => &s.item,
        };
        it.role == of.role && matches!(it.role, Role::Stem | Role::Slur) && it.addr == of.addr
    }

    /// The item for the upper staff's top line at `top` and the lower one's at `bottom`.
    fn at(&self, top: f32, bottom: f32) -> Item {
        let (item, follow) = match self {
            Across::Shape { item, follow, .. } => (item, follow),
            Across::Slur(s) => {
                let mut item = Item { shape: Shape::Path { cmds: s.path(bottom - top) }, ..s.item.clone() };
                translate(&mut item.shape, 0.0, top);
                return item;
            }
        };
        let mut item = item.clone();
        let more = bottom - top - MIN_STAFF_DISTANCE;
        let mut follow = follow.iter();
        let mut place = |y: &mut f32| *y += top + more * follow.next().copied().unwrap_or(0.0);
        match &mut item.shape {
            Shape::Glyph { y, .. } | Shape::Text { y, .. } => place(y),
            Shape::Line { y0, y1, .. } => {
                place(y0);
                place(y1);
            }
            Shape::Polygon { points } => points.iter_mut().for_each(|p| place(&mut p.1)),
            Shape::Path { cmds } => {
                for c in cmds {
                    match c {
                        PathCmd::Move(_, y) | PathCmd::Line(_, y) => place(y),
                        PathCmd::Cubic(_, a, _, b, _, y) => {
                            place(a);
                            place(b);
                            place(y);
                        }
                        PathCmd::Close => {}
                    }
                }
            }
        }
        item
    }
}

struct Drawer<'a> {
    ctx: &'a Context<'a>,
    staves: usize,
    /// Items per staff in staff coordinates.
    staff_items: Vec<Vec<Item>>,
    /// What reaches from one staff to the next.
    across: Vec<Across>,
    bars: Vec<BarAt>,
}

impl Drawer<'_> {
    fn push(&mut self, staff: usize, shape: Shape, role: Role, element: Option<u32>, addr: Addr) {
        let s = staff.min(self.staves - 1);
        self.staff_items[s].push(Item { shape, role, element, staff: Some(s as u16), addr });
    }

    #[allow(clippy::too_many_arguments)]
    fn glyph(&mut self, staff: usize, code: u32, x: f32, y: f32, scale: f32, role: Role, element: Option<u32>, addr: Addr) {
        self.push(staff, Shape::Glyph { code, x, y, scale }, role, element, addr);
    }

    /// The prefatory items of measure `k` standing at `place`, from `x`.
    fn pref(&mut self, items: &PrefItems, x: f32, k: usize, place: PrefPlace) {
        for it in &items.items {
            let addr = pref_addr(self.ctx, k, place, it.role, it.staff);
            self.glyph(it.staff, it.code, x + it.x, it.y, it.scale, it.role, None, addr);
        }
    }

    fn element(&self, measure: usize, voice: usize, event: usize) -> Option<u32> {
        self.ctx.elements.get(measure)?.get(voice)?.get(event).copied().flatten()
    }

    fn addr(&self, measure: usize, voice: usize, event: usize, part: EventPart) -> Addr {
        self.ctx.event_addr(measure, voice, event, part)
    }
}

/// Adds `tail` to a measure's column positions (and its end) over the springs after column
/// `col` (all of them for `None`), in proportion to their lengths: the room [`super::breaking::line_tail`]
/// keeps at the line end for the texts that reach past it.
fn stretch_tail(pos: &mut [f32], tail: f32, col: Option<usize>) {
    let from = col.map_or(0, |c| c + 1).min(pos.len().saturating_sub(1));
    let mut prev = 0.0;
    let lens: Vec<f32> = pos
        .iter()
        .map(|&p| {
            let l = p - prev;
            prev = p;
            l
        })
        .collect();
    let total: f32 = lens.iter().skip(from).sum();
    let mut x = 0.0;
    for (i, l) in lens.iter().enumerate() {
        let extra = if i < from {
            0.0
        } else if total > 1e-6 {
            tail * l / total
        } else if i + 1 == lens.len() {
            tail
        } else {
            0.0
        };
        x += l + extra;
        pos[i] = x;
    }
}

/// Draws the line `line` as system number `index` (0 = first of the piece).
pub fn draw<'a>(ctx: &Context<'a>, line: &Line, index: usize) -> SystemBlock<'a> {
    let font = ctx.font;
    let d = font.defaults();
    let staves = ctx.piece.staves.len().max(1);
    let n = ctx.cols.len();
    let (first, last) = (line.first, line.last.min(n.saturating_sub(1)));
    // The staves this system shows, top to bottom (every staff without hiding or merging).
    let shown = ctx.visibility.shown(first, last, index);
    let top = shown[0];
    let bottom = shown[shown.len() - 1];
    let sys = Context {
        line_first: Some(first),
        top,
        bottom,
        ..*ctx
    };
    let ctx = &sys;
    let mut dr = Drawer { ctx, staves, staff_items: vec![Vec::new(); staves], across: Vec::new(), bars: Vec::new() };

    // ---- horizontal
    // A contiguous range of measures in reading order. Keep the column
    // positions once, from spacing through the last drawing stage.
    let mut places = Vec::with_capacity((first..=last).count());
    // Each measure from its start (the first: after the line-start signs; the others: after
    // the bar line before them) to its closing bar line, for [`System::measure_x`].
    let mut measure_x: Vec<(f32, f32)> = Vec::new();
    let mut x = 0.0;
    if n > 0 {
        dr.pref(&ctx.pref[first].line_start, 0.0, first, PrefPlace::LineStart);
        if let Some((bx, kind)) = ctx.pref[first].line_start_bar {
            let a = repeat_start_at(ctx.piece, first).map_or(Addr::of(ctx.measure_target(first.saturating_sub(1), MeasurePart::Bar)), Addr::of);
            dr.bars.push((bx, kind, [a; 2]));
        }
        x = ctx.pref[first].line_start.width;
        for k in first..=last {
            let measure_start = x;
            if k > first {
                let p = &ctx.pref[k].mid_after;
                dr.pref(p, x, k, PrefPlace::MidAfter);
                x += p.width;
            }
            let mut pos = ctx.measure_spacing(k).positions(line.force);
            if k == last && line.tail > 0.0 {
                stretch_tail(&mut pos, line.tail, line.tail_col);
            }
            let start = x;
            x += pos.last().copied().unwrap_or(0.0);
            let end = x;
            pos.truncate(ctx.columns(k).columns.len());
            for cx in &mut pos {
                *cx += start;
            }
            if k < last {
                let p = &ctx.pref[k + 1].mid_before;
                dr.pref(p, x, k + 1, PrefPlace::MidBefore);
                x += p.width;
            } else if k + 1 < n {
                let p = &ctx.pref[k + 1].line_end_before;
                dr.pref(p, x, k + 1, PrefPlace::LineEndBefore);
                x += p.width;
            }
            places.push(MeasurePlace { measure: k, start, cols: pos, end, bar_x: x });
            measure_x.push((measure_start, x));
            let kind = ctx.bar_after(k, last);
            dr.bars.push((x, kind, bar_addrs(ctx, k, kind)));
            x += bar_width(kind, font);
        }
        if last + 1 < n {
            let p = &ctx.pref[last + 1].line_end_after;
            dr.pref(p, x, last + 1, PrefPlace::LineEndAfter);
            x += p.width;
        }
    }
    let end_x = x.max(1.0);

    // ---- notes
    let mut locate: HashMap<(usize, usize, usize), (usize, usize)> = HashMap::new();
    let mut notes = Vec::new();
    for place in &places {
        let k = place.measure;
        let mc = ctx.columns(k);
        for (ci, col) in mc.columns.iter().enumerate() {
            let cx = place.cols[ci];
            for (ni, note) in col.notes.iter().enumerate() {
                locate.insert((k, note.voice, note.event), (ci, ni));
                notes.push(PlacedNote {
                    measure: k, voice: note.voice, event: note.event, staff: note.staff,
                    x: cx, note, element: dr.element(k, note.voice, note.event),
                });
                draw_note(&mut dr, k, note, cx);
            }
            for c in &col.clefs {
                let part = MeasurePart::ClefChange { staff: c.staff as u16, change: c.change as u16 };
                let addr = Addr::of(ctx.measure_target(k, part));
                dr.glyph(c.staff, c.glyph, cx + c.x, c.y, c.scale, Role::Clef, None, addr);
            }
            for tie in &col.half_ties {
                let addr = match tie.source {
                    ties::HalfSource::Mark(mark) => ctx.event_addr(k, tie.voice, tie.event, EventPart::Mark(mark)),
                    ties::HalfSource::Tie(start, head) => ctx.event_addr(start.measure, start.voice, start.event, EventPart::Tie(head)),
                };
                let el = dr.element(k, tie.voice, tie.event);
                let cmds = ties::path(cx + tie.x0, tie.y, cx + tie.x1, tie.y, tie.dir, d);
                dr.push(tie.staff, Shape::Path { cmds }, Role::Tie, el, addr);
            }
            for a in &col.arpeggios {
                let el = dr.element(k, a.voice, a.event);
                let addr = ctx.mark_addr(k, a.voice, a.event, |m| matches!(m, Mark::Arpeggio));
                dr.push(a.staff, Shape::Path { cmds: columns::arpeggio_path(font, a, cx) }, Role::Other, el, addr);
            }
            for l in &col.ledgers {
                let y = staff_y(l.pos as f32);
                let addr = ledger_owner(ctx, k, col, l);
                dr.push(
                    l.staff,
                    Shape::Line { x0: cx + l.x0, y0: y, x1: cx + l.x1, y1: y, width: d.leger_line_thickness },
                    Role::LedgerLine,
                    None,
                    addr,
                );
            }
        }
        // Whole-bar rests, centred in the body.
        for r in &mc.measure_rests {
            let el = dr.element(k, r.voice, r.event);
            let addr = dr.addr(k, r.voice, r.event, EventPart::Whole);
            let cx = (place.start + place.end) / 2.0 - r.width / 2.0;
            dr.glyph(r.staff, r.glyph, cx, staff_y(r.pos as f32), 1.0, Role::Rest, el, addr);
        }
        draw_beams(&mut dr, k, place, &locate);
    }

    // ---- ties
    let line_start = places.first().map_or(0.0, |p| p.start - 0.3);
    let line_end = places.last().map_or(end_x, |p| p.bar_x - LINE_END_GAP);
    for link in ctx.ties {
        if link.across_clef { continue; } // Already drawn as two column-local arcs.
        let from_in = (first..=last).contains(&link.from.measure);
        let to_in = link.to.is_some_and(|(t, _)| (first..=last).contains(&t.measure));
        if !from_in && !to_in {
            continue;
        }
        draw_tie(&mut dr, link, from_in, to_in, &places, &locate, line_start, line_end);
    }

    // ---- glissandi, slurs, tuplets, lyrics, then marks: each stage sees what the ones before drew
    if n > 0 {
        // A stage adds ink to the staff, but the placed notes and columns are
        // immutable. Borrow them for all stages instead of rebuilding each time.
        type Stage = fn(&SystemView) -> Vec<Item>;
        // A slur over several systems can change its staff in another one.
        let changes_staff = ctx.piece.measures.iter().flat_map(|m| &m.voices).flat_map(|v| &v.events).any(|e| e.staff.is_some());
        for (i, stage) in [super::glissandi::draw as Stage, slurs::draw, tuplets::draw, lyrics::draw, marks::draw, voltas::draw].into_iter().enumerate() {
            let view = SystemView {
                ctx, first, last, top, bottom, measures: &places, notes: &notes,
                line_start, line_end, width: end_x, drawn: &dr.staff_items,
            };
            let mut added = stage(&view);
            if i == 0 {
                dr.across.extend(super::glissandi::cross(&view).into_iter().map(|l| Across::Shape { item: l.item, upper: l.upper, lower: l.lower, follow: l.follow.to_vec() }));
            } else if i == 1 && changes_staff {
                for s in slurs::cross::draw(&SystemView { drawn: &with(&dr.staff_items, &added), ..view }, &long_stems(&dr.across)) {
                    added.extend(s.parts());
                    dr.across.push(Across::Slur(s));
                }
            }
            for it in added {
                let s = usize::from(it.staff.unwrap_or(0)).min(staves - 1);
                debug_assert!(!it.addr.is_none(), "{:?} without an address", it.role);
                dr.staff_items[s].push(Item { staff: Some(s as u16), ..it });
            }
        }
    }

    // ---- bar lines per shown staff
    let lt = d.staff_line_thickness;
    let bars = std::mem::take(&mut dr.bars);
    for (bx, kind, addrs) in &bars {
        let (bx, (pieces, _)) = (*bx, bar_pieces(*kind, font));
        for &s in &shown {
            for (i, &(p, px, w)) in pieces.iter().enumerate() {
                let a = piece_addr(addrs, i, pieces.len());
                match p {
                    BarPiece::Thin | BarPiece::Thick => dr.push(
                        s,
                        Shape::Line { x0: bx + px + w / 2.0, y0: -lt / 2.0, x1: bx + px + w / 2.0, y1: 4.0 + lt / 2.0, width: w },
                        Role::BarLine,
                        None,
                        a,
                    ),
                    BarPiece::Dots => {
                        dr.glyph(s, REPEAT_DOT, bx + px, 1.5, 1.0, Role::BarLine, None, a);
                        dr.glyph(s, REPEAT_DOT, bx + px, 2.5, 1.0, Role::BarLine, None, a);
                    }
                }
            }
        }
    }

    // ---- staff lines of the shown staves
    for &s in &shown {
        let lines = ctx.piece.staves.get(s).map_or(5, |st| st.lines.max(1));
        let top = 2.0 - f32::from(lines - 1) / 2.0;
        for i in 0..lines {
            let y = top + f32::from(i);
            dr.staff_items[s].insert(
                0,
                Item {
                    shape: Shape::Line { x0: 0.0, y0: y, x1: end_x, y1: y, width: lt },
                    role: Role::StaffLine,
                    element: None,
                    staff: Some(s as u16),
                    addr: Addr::derived(Target::Staff { staff: s as u16, part: NamePart::Whole }),
                },
            );
        }
    }

    // ---- the shown staves' items, in shown order (a resting staff has nothing else)
    let mut all = std::mem::take(&mut dr.staff_items);
    let mut staff_items: Vec<Vec<Item>> = shown.iter().map(|&s| std::mem::take(&mut all[s])).collect();
    debug_assert!(
        all.iter().flatten().all(|it| resting_staff_role(it.role)),
        "a hidden staff drew {:?}",
        all.iter().flatten().map(|it| it.role).find(|&r| !resting_staff_role(r))
    );
    drop(all);

    // ---- vertical placement: the least distance of each shown staff's top line below the one
    // above
    let skylines: Vec<Skyline> = staff_items.iter().map(|its| Skyline::of(its, font, end_x)).collect();
    let mark_skylines: Vec<Skyline> = staff_items.iter().map(|its| mark_skyline(its, font, end_x)).collect();
    // Least distance by the ink alone (padding included), and the plain distance: that or the
    // gap's basic distance, whichever is larger.
    let ink: Vec<f32> = (1..shown.len())
        .map(|i| {
            let gap = skylines[i - 1].clearance(&skylines[i]) + STAFF_PADDING;
            // A mark under the upper staff and one over the lower staff at about the same x
            // keep the padding between their boxes: by their outlines alone an accent's tip
            // would nest into the open side of the other staff's accent.
            let marks = mark_skylines[i - 1].clearance(&mark_skylines[i]) + STAFF_PADDING;
            // Words keep more white to the staff below than notes do, so they read with their
            // own staff ([`lyrics::NEXT_STAFF_PAD`]).
            let words = if ctx.piece.lyrics.iter().any(|l| l.staff == shown[i - 1]) {
                let its: Vec<Item> = staff_items[i - 1].iter().filter(|it| it.role == Role::Lyric).cloned().collect();
                Skyline::of(&its, font, end_x).clearance(&skylines[i]) + lyrics::NEXT_STAFF_PAD
            } else {
                f32::NEG_INFINITY
            };
            gap.max(words).max(marks)
        })
        .collect();
    let gaps: Vec<f32> = (1..shown.len()).map(|i| ink[i - 1].max(staff_gap_between(ctx.piece, shown[i - 1], shown[i]).0)).collect();
    let stretch: Vec<f32> = (1..shown.len()).map(|i| staff_gap_between(ctx.piece, shown[i - 1], shown[i]).1).collect();
    // What reaches the other staff has kept its room; now it is drawn whole.
    let across = std::mem::take(&mut dr.across);
    if !across.is_empty() {
        for its in &mut staff_items {
            its.retain(|it| !across.iter().any(|a| a.stands_in(it)));
        }
    }

    // ---- bar number at the start of every system but the first (the top shown staff stays at
    // the top)
    let bar_number = (index > 0 && n > 0).then(|| {
        let label = ctx.piece.measures[first].label;
        let sky_top = skylines[0].top_between(0.0, 4.0).min(0.0);
        Item {
            shape: Shape::Text {
                text: label.to_string(),
                x: 0.0,
                y: sky_top - 0.6,
                size: BAR_NUMBER_SIZE,
                style: TextStyle::Regular,
                anchor: TextAnchor::Start,
            },
            role: Role::Text,
            element: None,
            staff: Some(top as u16),
            addr: Addr::derived(ctx.measure_target(first, MeasurePart::Whole)),
        }
    });
    let labels = ctx.labels[usize::from(index > 0)];
    // Every staff in order: the system names none ([`System::staves`]).
    let every = shown.len() == staves && shown.iter().enumerate().all(|(i, &s)| i == s);
    let stack = Stack {
        font,
        piece: ctx.piece,
        labels,
        staff_items,
        across,
        shown,
        every,
        gaps,
        ink,
        stretch,
        bars,
        bar_number,
        first,
        last,
        measure_x,
        first_label: ctx.piece.measures.get(first).map_or(first as u32, |m| m.label),
        last_label: ctx.piece.measures.get(last).map_or(last as u32, |m| m.label),
        end_x,
    };
    stack.into_block(0.0, 0.0)
}

/// The marks outside a staff's notes (articulations, dynamics, hairpins, texts) as boxes, each
/// [`MARK_REACH`] wider on both sides: what the marks of neighbouring staves keep apart by.
fn mark_skyline(items: &[Item], font: &Font, width: f32) -> Skyline {
    let boxes: Vec<Rect> = items
        .iter()
        .filter(|it| {
            matches!(
                it.role,
                Role::Articulation
                    | Role::Dynamic
                    | Role::Ottava
                    | Role::Hairpin
                    | Role::Text
                    | Role::Tempo
                    | Role::RehearsalMark
                    | Role::TextMark
            )
        })
        .map(|it| item_bounds(&it.shape, font))
        .collect();
    let (lo, hi) = boxes.iter().fold((0.0f32, width.max(0.0)), |(lo, hi), b| (lo.min(b.x0), hi.max(b.x1)));
    let mut sk = Skyline::empty(lo.max(-50.0) - MARK_REACH, hi + MARK_REACH);
    for b in boxes {
        sk.add(Rect::new(b.x0 - MARK_REACH, b.y0, b.x1 + MARK_REACH, b.y1));
    }
    sk
}

/// What a staff that rests through a system draws (and loses when the system hides it): rests
/// with their dots and ledger lines, clefs, keys and times (bar and staff lines are drawn only
/// for shown staves).
fn resting_staff_role(role: Role) -> bool {
    matches!(role, Role::Rest | Role::Dot | Role::LedgerLine | Role::Clef | Role::KeySignature | Role::TimeSignature)
}

/// The owner of a ledger line: the note of its column on its staff whose head needs it (one
/// beyond it on its side, over it in x), derived; else its staff.
fn ledger_owner(ctx: &Context, k: usize, col: &columns::Column, l: &columns::LedgerLine) -> Addr {
    let beyond = |p: i32| if l.pos > 0 { p >= l.pos } else { p <= l.pos };
    let owner = col.notes.iter().filter(|n| n.staff == l.staff).find_map(|n| {
        n.heads
            .iter()
            .find(|h| beyond(h.pos) && h.x < l.x1 && h.x + h.width > l.x0)
            .map(|h| ctx.event_addr(k, n.voice, n.event, EventPart::Head(h.index as u16)))
    });
    match owner {
        Some(a) if !a.is_none() => Addr { derived: true, ..a },
        _ => Addr::derived(Target::Staff { staff: l.staff as u16, part: NamePart::Whole }),
    }
}

/// A drawn system before its staves are stacked: what [`SystemBlock::restack`] needs to place
/// them again further apart when a page spreads its leftover height over the staves.
#[derive(Debug, Clone)]
struct Stack<'a> {
    font: &'a Font,
    piece: &'a Piece,
    labels: &'a Labels,
    /// Items per shown staff in staff coordinates.
    staff_items: Vec<Vec<Item>>,
    /// What reaches from one of them to the next.
    across: Vec<Across>,
    /// The shown staves by staff number, top to bottom (one per entry of `staff_items`).
    shown: Vec<usize>,
    /// `shown` is every staff in order: the system names no staves ([`System::staves`]).
    every: bool,
    /// Least distance from each shown staff's top line to the next one's (one fewer than
    /// shown staves).
    gaps: Vec<f32>,
    /// The part of `gaps` the ink needs (its clearance plus [`STAFF_PADDING`]).
    ink: Vec<f32>,
    /// Stretchability of each gap ([`staff_gap`]).
    stretch: Vec<f32>,
    bars: Vec<BarAt>,
    bar_number: Option<Item>,
    first: usize,
    last: usize,
    /// [`System::measure_x`].
    measure_x: Vec<(f32, f32)>,
    /// Bar labels of the first measure (the system start bar's owner) and of the last.
    first_label: u32,
    last_label: u32,
    end_x: f32,
}

impl<'a> Stack<'a> {
    /// The staff number of shown staff `i` (the drawing's single staff for a piece without
    /// staves).
    fn staff(&self, i: usize) -> usize {
        self.shown.get(i).copied().unwrap_or(i)
    }

    /// [`squeezed_gap_between`] the shown staves `i` and `i + 1`.
    fn squeezed_gap(&self, i: usize) -> f32 {
        squeezed_gap_between(self.piece, self.staff(i), self.staff(i + 1))
    }

    /// Places the staves apart by their least distances plus `force` times each gap's
    /// stretchability (at most [`super::pages::MAX_EXTRA_STAFF`] a gap), or `squeeze` closer
    /// in all ([`SystemBlock::squeeze`]); adds what spans staves (connecting bar lines, the
    /// system start with its names) and measures.
    fn into_block(self, force: f32, squeeze: f32) -> SystemBlock<'a> {
        let font = self.font;
        let staves = self.staff_items.len().max(1);
        let mut gaps: Vec<f32> = (1..staves).map(|s| self.gaps.get(s - 1).copied().unwrap_or(MIN_STAFF_DISTANCE)).collect();
        let mut overfull = 0.0;
        if squeeze > 0.0 {
            // First down to the ink's least distances (never nearer than the squeezed minimum
            // distances); for a system the page cannot hold that way, until the ink nearly
            // touches. Never further: the page grows instead.
            let ink = |s: usize| self.ink.get(s).copied().unwrap_or(0.0);
            let least: Vec<f32> = (1..staves).map(|s| ink(s - 1).max(self.squeezed_gap(s - 1)).min(gaps[s - 1])).collect();
            let rest = squeeze_gaps(&mut gaps, &least, squeeze);
            if rest > 0.0 {
                let touching: Vec<f32> =
                    (1..staves).map(|s| (ink(s - 1) - STAFF_PADDING + OVERFULL_PADDING).max(OVERFULL_STAFF_DISTANCE).min(gaps[s - 1])).collect();
                overfull = rest - squeeze_gaps(&mut gaps, &touching, rest);
            }
        }
        let mut tops = vec![0.0f32; staves];
        for s in 1..staves {
            let extra = super::pages::staff_extra(force, self.stretch.get(s - 1).copied().unwrap_or(IN_GROUP_STRETCH));
            tops[s] = tops[s - 1] + gaps[s - 1] + extra;
        }
        let mut items = Vec::new();
        for (s, its) in self.staff_items.iter().enumerate() {
            for it in its {
                let mut it = it.clone();
                translate(&mut it.shape, 0.0, tops[s]);
                items.push(it);
            }
        }

        let top_of = |staff: usize| self.shown.iter().position(|&s| s == staff).map(|i| tops[i]);
        for a in &self.across {
            let (upper, lower) = a.staves();
            if let (Some(top), Some(bottom)) = (top_of(upper), top_of(lower)) {
                items.push(a.at(top, bottom));
            }
        }

        // ---- connecting bar lines between neighbouring shown staves of one brace or bracket,
        // then the system start with its names
        let groups = &self.piece.groups;
        let connected = |s: usize| -> bool {
            let (a, b) = (self.staff(s), self.staff(s + 1));
            groups.iter().any(|g| matches!(g.kind, GroupKind::Brace | GroupKind::Bracket) && g.first <= a && b <= g.last)
        };
        for (bx, kind, addrs) in &self.bars {
            let (pieces, _) = bar_pieces(*kind, font);
            for s in 0..staves.saturating_sub(1) {
                if !connected(s) {
                    continue;
                }
                for (i, &(p, px, w)) in pieces.iter().enumerate() {
                    if p == BarPiece::Dots {
                        continue;
                    }
                    items.push(Item {
                        shape: Shape::Line { x0: bx + px + w / 2.0, y0: tops[s] + 4.0, x1: bx + px + w / 2.0, y1: tops[s + 1], width: w },
                        role: Role::BarLine,
                        element: None,
                        staff: None,
                        addr: piece_addr(addrs, i, pieces.len()),
                    });
                }
            }
        }
        let start = Addr::derived(Target::Measure { label: self.first_label, part: MeasurePart::Whole });
        // The names and delimiters by staff number: `None` for a staff not shown.
        let mut at: Vec<Option<f32>> = vec![None; self.piece.staves.len().max(1)];
        for (i, &t) in tops.iter().enumerate() {
            if let Some(slot) = at.get_mut(self.staff(i)) {
                *slot = Some(t);
            }
        }
        items.extend(self.labels.draw(self.piece, font, &at, start));
        if let Some(b) = &self.bar_number {
            // Above a bracket's curled tip where it reaches over the staff start (LilyPond's
            // number touches the curl).
            let mut b = b.clone();
            let nb = item_bounds(&b.shape, font);
            let tip = items
                .iter()
                .filter(|i| matches!(i.role, Role::Bracket | Role::Brace))
                .map(|i| item_bounds(&i.shape, font))
                .filter(|r| r.x0 < nb.x1 && nb.x0 < r.x1 && r.y0 < nb.y1)
                .map(|r| r.y0)
                .fold(f32::INFINITY, f32::min);
            if tip.is_finite() && nb.y1 > tip - BAR_NUMBER_CLEARANCE {
                translate(&mut b.shape, 0.0, tip - BAR_NUMBER_CLEARANCE - nb.y1);
            }
            items.push(b);
        }

        // ---- extents
        let mut above = 0.0f32;
        let mut below = tops[staves - 1] + 4.0;
        for it in &items {
            let b = item_bounds(&it.shape, font);
            above = above.max(-b.y0);
            below = below.max(b.y1);
        }
        let sky = Skyline::of(&items, font, self.end_x);
        SystemBlock {
            system: System {
                origin: (0.0, 0.0),
                first_measure: self.first,
                last_measure: self.last,
                staves: if self.every { Vec::new() } else { self.shown.iter().map(|&s| s as u16).collect() },
                staff_tops: tops.clone(),
                measure_x: self.measure_x.clone(),
                items,
            },
            above,
            below,
            lines_bottom: tops[staves - 1] + 4.0,
            width: self.end_x,
            label_width: self.labels.width,
            overfull,
            labels: (self.first_label, self.last_label),
            sky,
            stack: self,
        }
    }
}

impl<'a> SystemBlock<'a> {
    /// Number of shown staves, so one less gap between them.
    pub fn staves(&self) -> usize {
        self.stack.staff_items.len().max(1)
    }

    /// Stretchability of each gap between neighbouring staves ([`staff_gap`]).
    pub fn stretch(&self) -> &[f32] {
        &self.stack.stretch
    }

    /// The same system with its staves spread by a page's `force`: each gap between
    /// neighbouring staves grows by its stretchability times the force (capped,
    /// [`super::pages::staff_extra`]).
    pub fn restack(self, force: f32) -> SystemBlock<'a> {
        if force <= 0.0 {
            return self;
        }
        self.stack.into_block(force, 0.0)
    }

    /// How much shorter in all the distances between its staves can be before a gap reaches
    /// the least its ink allows or the squeezed minimum distance ([`SQUEEZED_STAFF_DISTANCE`],
    /// [`SQUEEZED_GROUP_DISTANCE`]): what [`SystemBlock::squeeze`] takes without going
    /// overfull. A page of several systems may use it to save a page ([`super::pages`]).
    pub fn squeeze_room(&self) -> f32 {
        let s = &self.stack;
        let ink = |i: usize| s.ink.get(i).copied().unwrap_or(0.0);
        (0..s.gaps.len()).map(|i| (s.gaps[i] - ink(i).max(s.squeezed_gap(i))).max(0.0)).sum()
    }

    /// The same system with the distances between its staves `amount` shorter in all, for a
    /// system taller than its page: each gap gives the same until it reaches the least its
    /// ink allows ([`STAFF_PADDING`] of white; at least [`SQUEEZED_STAFF_DISTANCE`] or
    /// [`SQUEEZED_GROUP_DISTANCE`], so below the plain 9 sp); where that
    /// is not enough, until the ink of neighbouring staves nearly touches
    /// ([`OVERFULL_PADDING`], at least [`OVERFULL_STAFF_DISTANCE`];
    /// [`SystemBlock::overfull`] says how far). It gives no more: staves in each other's ink
    /// cannot be read.
    pub fn squeeze(self, amount: f32) -> SystemBlock<'a> {
        self.stack.into_block(0.0, amount)
    }
}

fn draw_note(dr: &mut Drawer, measure: usize, note: &NoteLayout, cx: f32) {
    let el = dr.element(measure, note.voice, note.event);
    let whole = dr.addr(measure, note.voice, note.event, EventPart::Whole);
    let ctx = dr.ctx;
    let head = |i: usize| ctx.event_addr(measure, note.voice, note.event, EventPart::Head(i as u16));
    let st = note.staff;
    let sc = note.scale;
    for a in &note.accidentals {
        let y = staff_y(a.pos as f32);
        let addr = head(a.head);
        for &(code, gx) in &a.glyphs {
            dr.glyph(st, code, cx + gx, y, sc, Role::Accidental, el, addr);
        }
    }
    for h in &note.heads {
        let addr = head(h.index);
        dr.glyph(st, h.glyph, cx + h.x, staff_y(h.pos as f32), sc, Role::NoteHead, el, addr);
    }
    if let Some(r) = &note.rest {
        dr.glyph(st, r.glyph, cx + r.x, staff_y(r.pos as f32), sc, Role::Rest, el, whole);
    }
    for dot in &note.dots {
        dr.glyph(st, AUGMENTATION_DOT, cx + dot.x, staff_y(dot.pos as f32), sc, Role::Dot, el, whole);
    }
    if note.beam.is_none() {
        if let Some(s) = &note.stem {
            dr.push(
                st,
                Shape::Line { x0: cx + s.x, y0: s.base_y, x1: cx + s.x, y1: s.tip_y, width: s.thickness },
                Role::Stem,
                el,
                whole,
            );
        }
        if let Some(f) = &note.flag {
            dr.glyph(st, f.glyph, cx + f.x, f.y, sc, Role::Flag, el, whole);
        }
        if let Some(s) = &note.slash {
            dr.push(
                st,
                Shape::Line { x0: cx + s.x0, y0: s.y0, x1: cx + s.x1, y1: s.y1, width: s.thickness },
                Role::GraceSlash,
                el,
                whole,
            );
        }
    }
    if let Some(t) = note.tremolo.filter(|t| !t.beamed) {
        let addr = dr.ctx.mark_addr(measure, note.voice, note.event, |m| matches!(m, Mark::Tremolo { .. }));
        dr.glyph(st, columns::tremolo_glyph(t.strokes), cx + t.x, t.y, sc, Role::Other, el, addr);
    }
}

fn draw_beams(dr: &mut Drawer, k: usize, place: &MeasurePlace, locate: &HashMap<(usize, usize, usize), (usize, usize)>) {
    let ctx = dr.ctx;
    let Some(mn) = ctx.notated.measures.get(k) else { return };
    let mc = ctx.columns(k);
    let font = ctx.font;
    let d = font.defaults();
    for (vi, vn) in mn.voices.iter().enumerate() {
        for g in &vn.beams {
            if g.tremolo {
                draw_tremolo_pair(dr, k, vi, g, place, locate);
                continue;
            }
            let s = if g.dir == Dir::Up { 1.0 } else { -1.0 };
            let mut notes = Vec::new();
            let mut members: Vec<(&NoteLayout, f32)> = Vec::new();
            let (mut first, mut last) = (usize::MAX, 0);
            for (j, &ev) in g.events.iter().enumerate() {
                let Some(&(ci, ni)) = locate.get(&(k, vi, ev)) else { continue };
                let note = &mc.columns[ci].notes[ni];
                let Some(stem) = &note.stem else { continue };
                first = first.min(ci);
                last = last.max(ci);
                let cx = place.cols[ci];
                let count = g.counts.get(j).copied().unwrap_or(1);
                // Tremolo strokes need room between head and beam: the beam is placed as if
                // the head stood that much nearer it.
                let lift = note.tremolo.filter(|t| t.beamed).map_or(0.0, |t| strokes_lift(font, t.strokes, count, note.scale));
                notes.push(BeamNote {
                    x: cx + stem.x,
                    near_y: staff_y(stem.near_pos as f32) - s * lift,
                    base_y: stem.base_y,
                    count,
                });
                members.push((note, cx));
            }
            if notes.len() < 2 || notes.len() != g.events.len() {
                // Not every member could be found: draw the stems as they are.
                for (note, cx) in members {
                    draw_plain_stem(dr, k, note, cx);
                }
                continue;
            }
            // The beam belongs to its group, named by the group's first event.
            let beam_addr = dr.addr(k, vi, g.events[0], EventPart::Beam);
            let index_of = |ev: usize| g.events.iter().position(|&e| e == ev).unwrap_or(0);
            let segments: Vec<Segment> = g
                .segments
                .iter()
                .map(|s| Segment { level: s.level, first: index_of(s.first), last: index_of(s.last), hook: s.hook })
                .collect();
            let (note0, _) = members[0];
            let staff = note0.staff;
            let scale = note0.scale;
            let t = note0.stem.map_or(d.stem_thickness, |s| s.thickness);
            let head_w = note0.heads.first().map_or(1.18, |h| h.width);
            if members.iter().any(|(n, _)| n.staff != staff) {
                draw_cross_beam(dr, k, g, &members, &segments, place, (first, last), beam_addr);
                continue;
            }
            // The column layout already separates crossed stems horizontally.
            // At the final spacing include other attacks between the stems too,
            // even when a longer note in this group spans their onset.
            let mut ink = Vec::new();
            for ci in first..=last {
                for other in &mc.columns[ci].notes {
                    if other.staff != staff || other.side() == g.dir
                        || (other.voice == vi && other.layer == note0.layer) { continue; }
                    let boxes = other.glyph_head_boxes(font).chain(other.accidentals.iter().map(|a| a.bounds));
                    ink.extend(boxes.map(|b| b.translate(place.cols[ci], 0.0)));
                }
            }
            let layout = beams::layout_avoiding(&notes, g.dir, &segments, scale, t, head_w, d, &ink);
            for poly in layout.polygons {
                dr.push(staff, Shape::Polygon { points: poly }, Role::Beam, None, beam_addr);
            }
            let (bt, tr) = (d.beam_thickness * scale, beams::translation(d) * scale);
            for (j, ((note, cx), tip)) in members.iter().zip(&layout.tips).enumerate() {
                let Some(st) = &note.stem else { continue };
                let el = dr.element(k, note.voice, note.event);
                let whole = dr.addr(k, note.voice, note.event, EventPart::Whole);
                dr.push(
                    note.staff,
                    Shape::Line { x0: cx + st.x, y0: st.base_y, x1: cx + st.x, y1: *tip, width: st.thickness },
                    Role::Stem,
                    el,
                    whole,
                );
                let stack = bt + f32::from(g.counts.get(j).copied().unwrap_or(1).saturating_sub(1)) * tr;
                if let Some(tm) = note.tremolo.filter(|t| t.beamed) {
                    // Under the innermost beam, apart from the beams so the strokes do not read
                    // as beams, never nearer the head than its clearance (the beam was moved
                    // out for that by `strokes_lift`).
                    let code = columns::tremolo_glyph(tm.strokes);
                    let b = columns::bbox(font, code, note.scale);
                    let from = staff_y(st.near_pos as f32) - s * columns::TREMOLO_HEAD_CLEAR * note.scale;
                    let to = tip + s * (stack + columns::TREMOLO_TIP_CLEAR * note.scale);
                    let h = b.y1 - b.y0;
                    // Centre: next to the beam, or nearer it when the head clearance demands.
                    let at_beam = to + s * h / 2.0;
                    let at_head = from - s * h / 2.0;
                    let centre = if s * (at_head - at_beam) < 0.0 { (at_head + at_beam) / 2.0 } else { at_beam };
                    let y = centre - (b.y0 + b.y1) / 2.0;
                    let addr = ctx.mark_addr(k, note.voice, note.event, |m| matches!(m, Mark::Tremolo { .. }));
                    dr.glyph(note.staff, code, cx + tm.x, y, note.scale, Role::Other, el, addr);
                }
                if j == 0 && g.grace {
                    let e = ctx.piece.measures.get(k).and_then(|m| m.voices.get(vi)).and_then(|v| v.events.get(g.events[0]));
                    if e.is_some_and(|e| matches!(e.grace, Some(GraceKind::Acciaccatura | GraceKind::Slashed))) {
                        if let Some(sl) = beamed_slash(font, note, cx + st.x, *tip, g.dir, stack) {
                            dr.push(note.staff, sl, Role::GraceSlash, el, whole);
                        }
                    }
                }
            }
        }
    }
}

/// A beam over notes of both staves of a piano staff ([`crate::notation::BeamGroup::knee`] or
/// all stems to one side). It keeps its place to one staff: a beam between the staves and one
/// above them to the upper staff, one below them to the lower. The stems from the other staff
/// follow both ([`Across`]); their least length stands in their own staff until the staves are
/// placed, so the marks there and the distance of the staves reckon with it.
#[allow(clippy::too_many_arguments)]
fn draw_cross_beam(
    dr: &mut Drawer,
    k: usize,
    g: &crate::notation::BeamGroup,
    members: &[(&NoteLayout, f32)],
    segments: &[Segment],
    place: &MeasurePlace,
    (first, last): (usize, usize),
    beam_addr: Addr,
) {
    let ctx = dr.ctx;
    let font = ctx.font;
    let d = font.defaults();
    let mc = ctx.columns(k);
    let staves = || members.iter().map(|(n, _)| n.staff);
    let (Some(upper), Some(lower)) = (staves().min(), staves().max()) else { return };
    let anchor = if g.knee || g.dir == Dir::Up { upper } else { lower };
    let (note0, _) = members[0];
    let scale = note0.scale;
    let t = note0.stem.map_or(d.stem_thickness, |s| s.thickness);
    let head_w = note0.heads.first().map_or(1.18, |h| h.width);
    let count = |j: usize| g.counts.get(j).copied().unwrap_or(1);
    // Stem x, side, and the height of the head nearest the beam, with room for tremolo strokes.
    let near: Vec<(f32, f32, f32)> = members
        .iter()
        .enumerate()
        .filter_map(|(j, (n, cx))| {
            let st = n.stem?;
            let s = if st.dir == Dir::Up { 1.0 } else { -1.0 };
            let lift = n.tremolo.filter(|t| t.beamed).map_or(0.0, |t| strokes_lift(font, t.strokes, count(j), n.scale));
            Some((cx + st.x, s, staff_y(st.near_pos as f32) - s * lift))
        })
        .collect();
    if near.len() != members.len() {
        return;
    }
    // Other notes of the beam's staff in its way.
    let voice = (note0.voice, note0.layer);
    let mut ink = Vec::new();
    for ci in first..=last {
        for other in mc.columns[ci].notes.iter().filter(|o| o.staff == anchor && (o.voice, o.layer) != voice) {
            if g.knee || other.side() != g.dir {
                let boxes = other.glyph_head_boxes(font).chain(other.accidentals.iter().map(|a| a.bounds));
                ink.extend(boxes.map(|b| b.translate(place.cols[ci], 0.0)));
            }
        }
    }
    let layout = if g.knee {
        let notes: Vec<beams::KneeNote> = near
            .iter()
            .enumerate()
            .map(|(j, &(x, _, y))| {
                let below = members[j].0.staff == lower;
                beams::KneeNote { x, y: if below { y + MIN_STAFF_DISTANCE } else { y }, count: count(j), below }
            })
            .collect();
        beams::knee(&notes, segments, scale, t, head_w, d, (4.0, MIN_STAFF_DISTANCE), &ink)
    } else {
        // The beam goes by the notes of its own staff; one of the other staff counts as the
        // nearest of those.
        let own = |j: usize| {
            let on_staff = (0..members.len()).filter(|&i| members[i].0.staff == anchor);
            on_staff.min_by_key(|&i| i.abs_diff(j)).unwrap_or(j)
        };
        let notes: Vec<BeamNote> = near
            .iter()
            .enumerate()
            .map(|(j, &(x, _, _))| BeamNote { x, near_y: near[own(j)].2, base_y: near[own(j)].2, count: count(j) })
            .collect();
        beams::layout_avoiding(&notes, g.dir, segments, scale, t, head_w, d, &ink)
    };
    for points in layout.polygons {
        dr.push(anchor, Shape::Polygon { points }, Role::Beam, None, beam_addr);
    }
    for (j, ((note, cx), &tip)) in members.iter().zip(&layout.tips).enumerate() {
        let Some(st) = &note.stem else { continue };
        let el = dr.element(k, note.voice, note.event);
        let whole = dr.addr(k, note.voice, note.event, EventPart::Whole);
        let (x, s, near_y) = near[j];
        let line = |y0: f32, y1: f32| Shape::Line { x0: x, y0, x1: x, y1, width: st.thickness };
        if note.staff == anchor {
            dr.push(anchor, line(st.base_y, tip), Role::Stem, el, whole);
        } else {
            let least = beams::MIN_FREE[usize::from(count(j) > 1)] * note.scale;
            dr.push(note.staff, line(st.base_y, near_y - s * least), Role::Stem, el, whole);
            let (y0, y1, follow) = if anchor == upper {
                (st.base_y + MIN_STAFF_DISTANCE, tip, vec![1.0, 0.0])
            } else {
                (st.base_y, tip + MIN_STAFF_DISTANCE, vec![0.0, 1.0])
            };
            let item = Item { shape: line(y0, y1), role: Role::Stem, element: el, staff: Some(note.staff as u16), addr: whole };
            dr.across.push(Across::Shape { item, upper, lower, follow });
        }
        if let Some(tm) = note.tremolo.filter(|t| t.beamed) {
            // Next to the head: the rest of the stem may still grow.
            let code = columns::tremolo_glyph(tm.strokes);
            let b = columns::bbox(font, code, note.scale);
            let from = staff_y(st.near_pos as f32) - s * columns::TREMOLO_HEAD_CLEAR * note.scale;
            let y = from - s * (b.y1 - b.y0) / 2.0 - (b.y0 + b.y1) / 2.0;
            let addr = ctx.mark_addr(k, note.voice, note.event, |m| matches!(m, Mark::Tremolo { .. }));
            dr.glyph(note.staff, code, cx + tm.x, y, note.scale, Role::Other, el, addr);
        }
    }
}

/// The stems among `across`, for the slurs that end at them.
fn long_stems(across: &[Across]) -> Vec<slurs::cross::LongStem> {
    let stem = |a: &Across| match a {
        Across::Shape { item: Item { shape: Shape::Line { x1, y1, .. }, role: Role::Stem, element: Some(element), .. }, follow, .. } => {
            let lower = follow.last() == Some(&1.0);
            let tip = if lower { y1 - MIN_STAFF_DISTANCE } else { *y1 };
            Some(slurs::cross::LongStem { element: *element, x: *x1, tip, lower })
        }
        _ => None,
    };
    across.iter().filter_map(stem).collect()
}

/// The staves' items with `added`, each on its staff.
fn with(staff_items: &[Vec<Item>], added: &[Item]) -> Vec<Vec<Item>> {
    let mut all = staff_items.to_vec();
    for it in added {
        if let Some(its) = it.staff.and_then(|s| all.get_mut(usize::from(s))) {
            its.push(it.clone());
        }
    }
    all
}

/// How much nearer the beam a beamed note's head is taken to be so that its tremolo strokes
/// fit between head and beam even where the beam leaves the stem its least free length
/// ([`beams::MIN_FREE`], shortened as for a stem pointing away from the staff).
fn strokes_lift(font: &Font, strokes: u8, count: u8, scale: f32) -> f32 {
    let b = columns::bbox(font, columns::tremolo_glyph(strokes), scale);
    let least = (beams::MIN_FREE[usize::from(count > 1)] - beams::shorten(count)) * scale;
    let need = (columns::TREMOLO_HEAD_CLEAR + columns::TREMOLO_TIP_CLEAR) * scale + (b.y1 - b.y0);
    (need - least).max(0.0)
}

/// The slash through the first stem of a beamed acciaccatura group (LilyPond prints none,
/// Gould leaves it to the editor): at the
/// angle of the eighth flag's `graceNoteSlash` line, [`BEAMED_SLASH_LENGTH`] long, centred on
/// the stem between the head and the innermost beam, so it marks the stem and touches neither.
fn beamed_slash(font: &Font, note: &NoteLayout, stem_x: f32, tip: f32, dir: Dir, stack: f32) -> Option<Shape> {
    let st = note.stem?;
    let code = columns::flag_glyph(1, dir);
    let sl = columns::grace_slash(font, code, dir, (0.0, 0.0), 1.0, st.thickness)?;
    let (dx, dy) = (sl.x1 - sl.x0, sl.y1 - sl.y0);
    let norm = (dx * dx + dy * dy).sqrt().max(1e-3);
    let s = if dir == Dir::Up { 1.0 } else { -1.0 };
    let head_edge = staff_y(st.near_pos as f32) - s * 0.5 * note.scale;
    let beam_edge = tip + s * stack;
    let free = s * (head_edge - beam_edge);
    let len = (BEAMED_SLASH_LENGTH * note.scale).min(0.9 * free.max(0.0) * norm / dy.abs().max(1e-3));
    let (cx, cy) = (stem_x, (head_edge + beam_edge) / 2.0);
    let (hx, hy) = (dx / norm * len / 2.0, dy / norm * len / 2.0);
    Some(Shape::Line { x0: cx - hx, y0: cy - hy, x1: cx + hx, y1: cy + hy, width: sl.thickness })
}

/// Length of the slash on a beamed acciaccatura, at full size (scaled with the grace notes).
pub const BEAMED_SLASH_LENGTH: f32 = 1.6;

/// White between a floating tremolo beam and a stem or head (Gould, "Tremolos": the beams of
/// a two-note tremolo on half and whole notes do not touch the stems).
pub const TREMOLO_BEAM_GAP: f32 = 0.5;
/// Longest beam of a two-note tremolo between whole notes: a short slanted stack between the
/// heads (Gould, "Tremolos"), not a bar joining them.
pub const TREMOLO_STEMLESS_LENGTH: f32 = 2.0;

/// A two-note tremolo ([`crate::notation::BeamGroup::tremolo`]): with stems, a beam group of
/// the tremolo's beams whose first beams (as many as the written value has flags) join the
/// stems and whose others stop [`TREMOLO_BEAM_GAP`] short of them; without stems (whole notes),
/// the beams float between the heads, centred on the line through the chords' middles and
/// sloped like a beam of two notes (at most one space).
fn draw_tremolo_pair(
    dr: &mut Drawer,
    k: usize,
    vi: usize,
    g: &crate::notation::BeamGroup,
    place: &MeasurePlace,
    locate: &HashMap<(usize, usize, usize), (usize, usize)>,
) {
    let ctx = dr.ctx;
    let font = ctx.font;
    let d = font.defaults();
    let mc = ctx.columns(k);
    let members: Vec<(&NoteLayout, f32)> = g
        .events
        .iter()
        .filter_map(|&ev| locate.get(&(k, vi, ev)).map(|&(ci, ni)| (&mc.columns[ci].notes[ni], place.cols[ci])))
        .collect();
    let [(a, ax), (b, bx)] = members[..] else {
        for (note, cx) in members {
            draw_plain_stem(dr, k, note, cx);
        }
        return;
    };
    let n = g.counts.first().copied().unwrap_or(1).max(1);
    let scale = a.scale;
    let gap = TREMOLO_BEAM_GAP * scale;
    let staff = a.staff;
    // The beams belong to the `\repeat tremolo` (its mark on the first note).
    let beam_addr = ctx.mark_addr(k, vi, g.events[0], |m| matches!(m, Mark::TremoloPair { start: true, .. }));
    match (a.stem, b.stem) {
        (Some(sa), Some(sb)) => {
            let notes = [
                BeamNote { x: ax + sa.x, near_y: staff_y(sa.near_pos as f32), base_y: sa.base_y, count: n },
                BeamNote { x: bx + sb.x, near_y: staff_y(sb.near_pos as f32), base_y: sb.base_y, count: n },
            ];
            let segments: Vec<Segment> = (1..=n).map(|level| Segment { level, first: 0, last: 1, hook: None }).collect();
            let head_w = a.heads.first().map_or(1.18, |h| h.width);
            let layout = beams::layout(&notes, g.dir, &segments, scale, sa.thickness, head_w, d);
            let attached = a.flags.min(n);
            let (x0, x1) = (notes[0].x + sa.thickness / 2.0 + gap, notes[1].x - sb.thickness / 2.0 - gap);
            for (poly, seg) in layout.polygons.into_iter().zip(&segments) {
                if seg.level <= attached {
                    dr.push(staff, Shape::Polygon { points: poly }, Role::Beam, None, beam_addr);
                } else if x1 > x0 + 0.2 {
                    dr.push(staff, Shape::Polygon { points: cut_beam(&poly, x0, x1) }, Role::Beam, None, beam_addr);
                }
            }
            for ((note, cx), tip) in [(a, ax), (b, bx)].iter().zip(&layout.tips) {
                let Some(st) = &note.stem else { continue };
                let el = dr.element(k, note.voice, note.event);
                let whole = dr.addr(k, note.voice, note.event, EventPart::Whole);
                dr.push(
                    note.staff,
                    Shape::Line { x0: cx + st.x, y0: st.base_y, x1: cx + st.x, y1: *tip, width: st.thickness },
                    Role::Stem,
                    el,
                    whole,
                );
            }
        }
        _ => {
            for (note, cx) in [(a, ax), (b, bx)] {
                draw_plain_stem(dr, k, note, cx);
            }
            let middle = |nl: &NoteLayout| {
                let lo = nl.heads.iter().map(|h| h.pos).min().unwrap_or(0);
                let hi = nl.heads.iter().map(|h| h.pos).max().unwrap_or(0);
                staff_y((lo + hi) as f32 / 2.0)
            };
            let left = ax + a.heads.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max) + gap;
            let right = bx + b.heads.iter().map(|h| h.x).fold(f32::INFINITY, f32::min) - gap;
            if right <= left + 0.2 {
                return;
            }
            // Short strokes centred between the heads rather than a bridge from head to head.
            let len = (right - left).min(TREMOLO_STEMLESS_LENGTH * scale);
            let (x0, x1) = ((left + right - len) / 2.0, (left + right + len) / 2.0);
            let (ya, yb) = (middle(a), middle(b));
            let steps = ((ya - yb) * 2.0).round() as i32;
            let rise = -beams::ideal_rise(steps).clamp(-1.0, 1.0) * scale;
            let mid = (ya + yb) / 2.0;
            let t = d.beam_thickness * scale;
            let tr = beams::translation(d) * scale;
            let stack = t + f32::from(n - 1) * tr;
            for level in 0..n {
                let off = -stack / 2.0 + t / 2.0 + f32::from(level) * tr;
                let y = |x: f32| mid + rise * ((x - x0) / (x1 - x0) - 0.5) + off;
                let points = vec![(x0, y(x0) - t / 2.0), (x1, y(x1) - t / 2.0), (x1, y(x1) + t / 2.0), (x0, y(x0) + t / 2.0)];
                dr.push(staff, Shape::Polygon { points }, Role::Beam, None, beam_addr);
            }
        }
    }
}

/// A beam polygon (outer edge then inner edge, as [`beams::layout`] makes them) cut to the
/// x range `x0..x1`.
fn cut_beam(poly: &[(f32, f32)], x0: f32, x1: f32) -> Vec<(f32, f32)> {
    let at = |p: (f32, f32), q: (f32, f32), x: f32| {
        let f = if (q.0 - p.0).abs() < 1e-6 { 0.0 } else { (x - p.0) / (q.0 - p.0) };
        (x, p.1 + f * (q.1 - p.1))
    };
    let (o0, o1, i1, i0) = (poly[0], poly[1], poly[2], poly[3]);
    vec![at(o0, o1, x0), at(o0, o1, x1), at(i0, i1, x1), at(i0, i1, x0)]
}

fn draw_plain_stem(dr: &mut Drawer, k: usize, note: &NoteLayout, cx: f32) {
    let Some(s) = &note.stem else { return };
    let el = dr.element(k, note.voice, note.event);
    let whole = dr.addr(k, note.voice, note.event, EventPart::Whole);
    dr.push(note.staff, Shape::Line { x0: cx + s.x, y0: s.base_y, x1: cx + s.x, y1: s.tip_y, width: s.thickness }, Role::Stem, el, whole);
}

#[allow(clippy::too_many_arguments)]
fn draw_tie(
    dr: &mut Drawer,
    link: &TieLink,
    from_in: bool,
    to_in: bool,
    places: &[MeasurePlace],
    locate: &HashMap<(usize, usize, usize), (usize, usize)>,
    line_start: f32,
    line_end: f32,
) {
    let ctx = dr.ctx;
    let d = ctx.font.defaults();
    // A note of this system as placed: its column and the column's x.
    let placed = |r: NoteRef| -> Option<ties::Placed> {
        let &(ci, ni) = locate.get(&(r.measure, r.voice, r.event))?;
        if r.measure >= ctx.cols.len() {
            return None;
        }
        let column = &ctx.columns(r.measure).columns.get(ci)?.notes;
        let cx = places.get(r.measure.checked_sub(ctx.line_first?)?)?.cols.get(ci).copied()?;
        Some(ties::Placed { column, note: column.get(ni)?, cx })
    };
    let from = if from_in { placed(link.from) } else { None };
    let to = if to_in { link.to.and_then(|(r, _)| placed(r)) } else { None };
    if from.is_none() && to.is_none() {
        return;
    }
    // A tie as the stem rule draws it in this system, past every stem beside its heads where it
    // stays attached: its ink box.
    let ruled = |l: &TieLink| {
        let (a, b) = (placed(l.from), l.to.and_then(|(r, _)| placed(r)));
        ties::drawn_ends(l, a, b, line_start, line_end, d, |_, _| false).map(|(x0, y0, x1, y1)| ties::ink(x0, y0, x1, y1, l.dir, d))
    };
    // The stems it keeps crossing: where moved past the stems a tie of that note and a tie of
    // this chord there would lie on each other ([`ties::keeps_path`]).
    let head_pos = |p: &Option<ties::Placed>, index: usize| p.and_then(|p| p.note.heads.iter().find(|h| h.index == index).map(|h| h.pos)).unwrap_or(0);
    let keep = |o: &NoteLayout, at_start: bool| {
        let (at, pos) = match (at_start, link.to) {
            (true, _) => (link.from, head_pos(&from, link.from_head)),
            (false, Some((r, head))) => (r, head_pos(&to, head)),
            (false, None) => return false,
        };
        ties::keeps_path(ties::ties_towards(ctx.ties, o, at.measure, at_start, pos, link.dir), ties::chord_ties(ctx.ties, at, at_start), ruled)
    };
    let Some((x0, y0, x1, y1)) = ties::drawn_ends(link, from, to, line_start, line_end, d, keep) else { return };
    let staff = from.or(to).map_or(0, |p| p.note.staff);
    let el = match from {
        Some(p) => dr.element(link.from.measure, p.note.voice, p.note.event),
        None => link.to.and_then(|(r, _)| dr.element(r.measure, r.voice, r.event)),
    };
    // Both halves of a broken tie belong to the head it starts from (`~` on that head).
    let addr = ctx.event_addr(link.from.measure, link.from.voice, link.from.event, EventPart::Tie(link.from_head as u16));
    let cmds = link.path(x0, y0, x1, y1, d);
    dr.push(staff, Shape::Path { cmds }, Role::Tie, el, addr);
}

/// Moves a shape.
pub fn translate(shape: &mut Shape, dx: f32, dy: f32) {
    match shape {
        Shape::Glyph { x, y, .. } | Shape::Text { x, y, .. } => {
            *x += dx;
            *y += dy;
        }
        Shape::Line { x0, y0, x1, y1, .. } => {
            *x0 += dx;
            *x1 += dx;
            *y0 += dy;
            *y1 += dy;
        }
        Shape::Polygon { points } => {
            for p in points {
                p.0 += dx;
                p.1 += dy;
            }
        }
        Shape::Path { cmds } => {
            for c in cmds {
                match c {
                    PathCmd::Move(x, y) | PathCmd::Line(x, y) => {
                        *x += dx;
                        *y += dy;
                    }
                    PathCmd::Cubic(a, b, c2, d2, x, y) => {
                        *a += dx;
                        *b += dy;
                        *c2 += dx;
                        *d2 += dy;
                        *x += dx;
                        *y += dy;
                    }
                    PathCmd::Close => {}
                }
            }
        }
    }
}

/// Top and bottom ink of a staff (or of a whole system) in narrow bins of x: the highest and
/// lowest ink over each [`Skyline::BIN`] of x, so a bass chord's stem and the treble's low
/// notes interleave as far as their real shapes allow. Each shape enters by its true extent:
/// glyphs by their outlines, texts by their boxes, lines as their stroke rectangles, beams and
/// other polygons by their edges, curves (slurs, ties, braces) flattened into short chords.
/// No horizontal padding: shapes clear each other by their real ink, so staves stand no
/// further apart than what is drawn needs (two heads 0.4 sp apart in x interleave; a dot of a
/// bass chord may stand under the box of the treble's `mp`, under its `m`); a box would keep
/// staves apart for white that is no collision.
///
/// Bins are conservative: a shape counts in every bin it touches, so a clearance is never
/// smaller than the true one and at most one bin wider in x.
#[derive(Debug, Clone, PartialEq)]
pub struct Skyline {
    /// x of the left edge of bin 0 (a multiple of [`Skyline::BIN`]).
    x0: f32,
    /// Highest ink per bin (least y); `INFINITY` where there is none.
    top: Vec<f32>,
    /// Lowest ink per bin (greatest y); `NEG_INFINITY` where there is none.
    bottom: Vec<f32>,
}

/// Chords per cubic curve when a path enters a skyline: at most 0.02 sp from a slur.
const CURVE_STEPS: usize = 12;

impl Skyline {
    /// Bin width: an eighth of a space, fine enough that a
    /// stem 0.13 sp wide shadows no more than two bins.
    pub const BIN: f32 = 0.125;

    /// An empty skyline covering x from `x0` to `x1`.
    pub fn empty(x0: f32, x1: f32) -> Skyline {
        let a = (x0.min(x1) / Self::BIN).floor() - 1.0;
        let b = (x0.max(x1) / Self::BIN).ceil() + 1.0;
        let bins = (b - a).max(1.0) as usize;
        Skyline { x0: a * Self::BIN, top: vec![f32::INFINITY; bins], bottom: vec![f32::NEG_INFINITY; bins] }
    }

    /// The skyline of the given items (in one coordinate system).
    pub fn of(items: &[Item], font: &Font, width: f32) -> Skyline {
        let bounds: Vec<Rect> = items.iter().map(|it| item_bounds(&it.shape, font)).collect();
        let (lo, hi) = bounds.iter().fold((0.0f32, width.max(0.0)), |(lo, hi), b| (lo.min(b.x0), hi.max(b.x1)));
        let mut sk = Skyline::empty(lo.max(-50.0), hi);
        // Glyphs by their outlines (an `mp` is its box only under the p's descender), each
        // outline read once.
        let mut outlines: HashMap<u32, std::sync::Arc<[PathCmd]>> = HashMap::new();
        for (it, b) in items.iter().zip(&bounds) {
            if let Shape::Glyph { code, x, y, scale } = it.shape {
                let o = outlines.entry(code).or_insert_with(|| font.shared_outline(code));
                if !o.is_empty() {
                    sk.add_path(o, scale, x, y);
                    continue;
                }
            }
            sk.add_shape(&it.shape, *b);
        }
        sk
    }

    fn bin(&self, x: f32) -> isize {
        ((x - self.x0) / Self::BIN).floor() as isize
    }

    fn bin_x(&self, i: usize) -> f32 {
        self.x0 + i as f32 * Self::BIN
    }

    /// Bins touched by x0..=x1, clamped to the skyline.
    fn range(&self, x0: f32, x1: f32) -> std::ops::Range<usize> {
        let n = self.top.len() as isize;
        let a = self.bin(x0.min(x1)).clamp(0, n);
        let b = (self.bin(x0.max(x1)) + 1).clamp(0, n);
        a as usize..b as usize
    }

    fn mark(&mut self, i: usize, y0: f32, y1: f32) {
        self.top[i] = self.top[i].min(y0.min(y1));
        self.bottom[i] = self.bottom[i].max(y0.max(y1));
    }

    /// A box.
    pub fn add(&mut self, r: Rect) {
        for i in self.range(r.x0, r.x1) {
            self.mark(i, r.y0, r.y1);
        }
    }

    /// A straight piece of an outline: in every bin it crosses, its y where it enters and
    /// leaves the bin.
    pub fn add_segment(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32)) {
        let dx = bx - ax;
        let y_at = |x: f32| if dx.abs() < 1e-6 { ay } else { ay + (x - ax) / dx * (by - ay) };
        let (l, r) = (ax.min(bx), ax.max(bx));
        for i in self.range(l, r) {
            let (x0, x1) = (self.bin_x(i).max(l), (self.bin_x(i) + Self::BIN).min(r));
            if dx.abs() < 1e-6 {
                self.mark(i, ay, by);
            } else {
                self.mark(i, y_at(x0), y_at(x1));
            }
        }
    }

    /// A shape by its true extent (`bounds` is its box, used for texts and for glyphs, which
    /// [`Skyline::of`] adds by their outlines when the font has them).
    pub fn add_shape(&mut self, shape: &Shape, bounds: Rect) {
        match shape {
            Shape::Glyph { .. } | Shape::Text { .. } => self.add(bounds),
            Shape::Line { x0, y0, x1, y1, width } => {
                let (dx, dy) = (x1 - x0, y1 - y0);
                let len = (dx * dx + dy * dy).sqrt();
                if len < 1e-6 {
                    return;
                }
                let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
                let c = [(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)];
                self.add_polygon(&c);
            }
            Shape::Polygon { points } => self.add_polygon(points),
            Shape::Path { cmds } => self.add_path(cmds, 1.0, 0.0, 0.0),
        }
    }

    /// A path scaled by `scale` and moved by (`dx`, `dy`): its outline flattened into short
    /// chords ([`CURVE_STEPS`] per cubic).
    pub fn add_path(&mut self, cmds: &[PathCmd], scale: f32, dx: f32, dy: f32) {
        let p = |x: f32, y: f32| (x * scale + dx, y * scale + dy);
        let mut cur = (0.0, 0.0);
        let mut start = cur;
        for c in cmds {
            match *c {
                PathCmd::Move(x, y) => {
                    cur = p(x, y);
                    start = cur;
                }
                PathCmd::Line(x, y) => {
                    let q = p(x, y);
                    self.add_segment(cur, q);
                    cur = q;
                }
                PathCmd::Cubic(x1, y1, x2, y2, x, y) => {
                    let (c1, c2, q) = (p(x1, y1), p(x2, y2), p(x, y));
                    let p0 = cur;
                    let mut prev = p0;
                    for k in 1..=CURVE_STEPS {
                        let t = k as f32 / CURVE_STEPS as f32;
                        let u = 1.0 - t;
                        let (a, b, e, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        let r = (a * p0.0 + b * c1.0 + e * c2.0 + d * q.0, a * p0.1 + b * c1.1 + e * c2.1 + d * q.1);
                        self.add_segment(prev, r);
                        prev = r;
                    }
                    cur = q;
                }
                PathCmd::Close => {
                    self.add_segment(cur, start);
                    cur = start;
                }
            }
        }
    }

    fn add_polygon(&mut self, points: &[(f32, f32)]) {
        for (k, &p) in points.iter().enumerate() {
            self.add_segment(p, points[(k + 1) % points.len()]);
        }
    }

    /// Least distance between this skyline's origin and the origin of `below` (placed `dx`
    /// further right) so that no ink of `below` comes above this one's lowest ink at the same
    /// x: the maximum over x of (this bottom - below's top). `NEG_INFINITY` when they share
    /// no x.
    pub fn clearance_shifted(&self, below: &Skyline, dx: f32) -> f32 {
        let mut need = f32::NEG_INFINITY;
        for (j, &t) in below.top.iter().enumerate() {
            if !t.is_finite() {
                continue;
            }
            let x = below.bin_x(j) + dx;
            // The bins of this skyline under below's bin j (one or two when dx is off-grid).
            for i in self.range(x + 1e-4, x + Self::BIN - 1e-4) {
                let b = self.bottom[i];
                if b.is_finite() {
                    need = need.max(b - t);
                }
            }
        }
        need
    }

    /// [`Skyline::clearance_shifted`] for two skylines that start at the same x.
    pub fn clearance(&self, below: &Skyline) -> f32 {
        self.clearance_shifted(below, 0.0)
    }

    /// Highest ink between two x (0 when there is none higher).
    pub fn top_between(&self, x0: f32, x1: f32) -> f32 {
        self.range(x0, x1).map(|i| self.top[i]).filter(|t| t.is_finite()).fold(0.0, f32::min)
    }

    /// Lowest ink between two x (`below` when there is none lower).
    pub fn bottom_between(&self, x0: f32, x1: f32, below: f32) -> f32 {
        self.range(x0, x1).map(|i| self.bottom[i]).filter(|b| b.is_finite()).fold(below, f32::max)
    }

    /// Highest and lowest ink over the whole skyline.
    pub fn extent(&self) -> Option<(f32, f32)> {
        let t = self.top.iter().copied().filter(|t| t.is_finite()).fold(f32::INFINITY, f32::min);
        let b = self.bottom.iter().copied().filter(|b| b.is_finite()).fold(f32::NEG_INFINITY, f32::max);
        (t.is_finite() && b.is_finite()).then_some((t, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_enter_skylines_by_their_outlines() {
        // An `mp`: its box reaches down to the p's descender, its outline only under the p.
        let font = crate::DEFAULT_FONT.font();
        let code = 0xE52C;
        let b = font.bbox(code).expect("mp");
        let it = Item { shape: Shape::Glyph { code, x: 0.0, y: 0.0, scale: 1.0 }, role: Role::Dynamic, element: None, staff: None, addr: Addr::NONE };
        let sk = Skyline::of(&[it], font, b.x1);
        let w = b.x1 - b.x0;
        let under_m = sk.bottom_between(b.x0 + 0.1 * w, b.x0 + 0.3 * w, f32::NEG_INFINITY);
        let under_p = sk.bottom_between(b.x1 - 0.3 * w, b.x1 - 0.1 * w, f32::NEG_INFINITY);
        assert!(under_m < b.y1 - 0.3, "m reaches {under_m}, box {b:?}");
        assert!((under_p - b.y1).abs() < 0.05, "p reaches {under_p}, box {b:?}");
        // Never below the box, never wider.
        let (top, bottom) = sk.extent().unwrap();
        assert!(top >= b.y0 - 1e-3 && bottom <= b.y1 + 1e-3);
    }
}
