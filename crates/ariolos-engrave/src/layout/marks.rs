//! Marks around the notes, the last drawing stage of a system (after slurs and tuplets, whose
//! curves and brackets it sees as ink): articulations, ornaments, fermatas and fingerings on
//! their notes; dynamics, hairpins, spelled-out crescendos and texts in rows; tempo marks,
//! rehearsal marks and section labels above the system; piano pedal marks.
//!
//! Rules (sources next to the constants; [lit] = Gould "Behind Bars" from memory, page not
//! checked):
//! - Scripts sit on the notehead side, opposite the stem; in a staff with several voices on the
//!   voice's own side (its stem side), centred on the stem there [lit]. Fermatas, ornaments,
//!   bowings and fingerings go above, fingerings below the lowest staff of a piano [lit]. `^`
//!   and `_` force the side.
//! - Stacking from the note outward: staccato, tenuto; accent, marcato; bowings; fingering;
//!   ornaments; fermata: the marks of the attack and the length nearest the head, those that
//!   hold over the whole note outermost, so each reads with its note [lit].
//! - A finger change is one script: digit, dash, digit on one baseline, set by their ink with
//!   [`FINGER_DASH_GAP`] around the dash, so the three read as one change. It stands
//!   on the head column, also on the stem side where a digit alone stands on the stem, as it is
//!   too wide for the stem; the fingerings stacked with it share its
//!   column. In the gap between staves joined by bar lines (where the system shows the next
//!   staff of the brace or bracket) it keeps [`FINGER_BAR_PAD`] from them and moves along the bar
//!   when a long change would reach one (`1-2-3-4-5` on a first note); the spacing widens a bar
//!   too narrow for that ([`change_rods`]). A chord's fingerings
//!   of one side stack by pitch, the top number for the top note, on both sides: above the
//!   lowest member's stands nearest, below the highest's [lit: piano editions; LilyPond splits a
//!   chord's fingerings up and down instead]. A whole chord's fingerings stand beyond the
//!   members', in source order. The voices of one moment on a staff with fingerings on one side
//!   stack them together in the same pitch order, from the outermost of their notes and nearer
//!   scripts, so the numbers read in pitch order as one chord's do. Neighbouring changes get no
//!   room of their own: closer than
//!   [`FINGER_CHANGE_HPAD`] on one baseline the later one steps outward, so they never run
//!   together as LilyPond's do on sixteenths.
//! - Staccato and tenuto may stand inside the staff, centred in a space, which holds them
//!   without touching a line; every other script is too large for a space and stays outside
//!   the lines [lit].
//! - Ornaments and fermatas of neighbouring notes stand in one row, [`ORNAMENT_GAP`] apart and
//!   clear of the bar lines: the bar gives them the room ([`script_rods`]), so a run of them never
//!   climbs (Bravura's precomposed ornaments are 3 to 4 sp wide).
//! - Each script takes the nearest free place outward from its note: inside a slur when the
//!   slur left room (marks of duration inside [lit]), else outside it.
//!   A script never drifts away to a neighbour's ledger lines, where it would read as that
//!   note's.
//! - Dynamics below the staff, centred on the head by the glyph's optical centre (SMuFL
//!   `opticalCenter`); above on a staff with lyrics (vocal music) and for the upper part
//!   while a lower part is written on the same staff outside a piano [lit]. A whole-bar rest's
//!   dynamics and hairpins belong to its bar's first moment, at that column, where they take
//!   effect, not at the middle where the rest is drawn; its texts stay
//!   over the centred rest. Hairpins start at the head (or after its dynamic) and end before
//!   the next dynamic, or with `\!` at the right edge of that note, or at the bar line when the
//!   end note starts a later bar, so the hairpin does not run into the bar of its goal. Across a
//!   line break both pieces stay half
//!   open, so neither reads as a complete hairpin [lit]; a piece that would only reach the first
//!   note of the next line is not drawn: a stub that short reads as a stray mark ("- f").
//! - A swell: a hairpin ending at a note with no dynamic where the next one starts ends before
//!   the note, with or without `\!`, and the next continues its row from the note, so the swell
//!   reads as one shape on one row; where
//!   the first, at its least length, ends later than that, the next starts [`HAIRPIN_GAP`]
//!   after it. On short spacers under a held note, which have no column, the spacing gives the
//!   hairpins their least length ([`spacer_rods`]) and the spacers move within that room, so
//!   the swell keeps its row and its bar and a dynamic ending it on a spacer keeps the row. A
//!   hairpin on a spacer starts [`HAIRPIN_GAP`] after the dynamic before it in its stream
//!   ([`prior_dynamic`]), with that room given the same way (on a spacer at that dynamic's
//!   column by [`lane_rods`]), so the two keep one row.
//! - Where bar lines run through the gap of a lane (brace or bracket), its dynamics keep
//!   [`DYNAMIC_BAR_PAD`] from the bar lines before and after their bar. The bar gives the room
//!   ([`edge_rods`]) and the dynamic stays centred on its note (moving it would take it off
//!   its note); no room at
//!   a line start, where no bar line stands. Only the dynamic of a whole-bar rest in a bar
//!   without columns moves right instead. The same rods give a hairpin into the next bar's
//!   first dynamic its least length before that dynamic.
//! - Hairpins and spelled-out crescendos pair with their ends per stream and per `<< \\ >>`
//!   branch, once for the piece ([`spanners`]; LilyPond pairs per branch voice): each branch
//!   keeps its own, a branch may end the stream's, the stream's next mark ends the branches'.
//!   One that nothing ends is drawn to its own bar line and warned ([`super::unterminated`]);
//!   LilyPond drops it with the dynamic on its note. A branch's hairpin ending where only the
//!   other branch has a dynamic ends before that dynamic.
//! - A hairpin after an expression text on its note starts after the text when that leaves it
//!   its least length before its end; else at its note (after its dynamic), and the text takes
//!   the row below, so the hairpin keeps both its note and its length. No hairpin runs over its
//!   end dynamic: one that
//!   would reach it lets the dynamic leave its row, as a long `cresc.` word does.
//! - A text of several runs ([`TextRun`]: `\markup { \bold "Solo" \italic "dolce" }`) stands
//!   on one baseline, each run in its style, one word space apart (in the style of the run
//!   before), all with the address of their mark. A text that begins in italics is expression
//!   text.
//! - Dynamics that SMuFL has no one glyph for (`sp`, `spp`, `sff`) are set letter by letter
//!   with the font's spacing of each pair ([`letter_kern`]) and centred by their advance, as a
//!   glyph is by its optical centre. Two dynamics on one note stand side by side,
//!   [`ONE_NOTE_GAP`] apart, ink to ink.
//! - Dynamics, hairpins and expression texts of a staff side form one lane, other texts a lane
//!   of their own; lanes are placed in rows of shared height ([`outside::place_lane`]), which
//!   avoids LilyPond's staircase of dynamics and texts. [`lane_rods`] asks the spacing for
//!   the horizontal room that keeps the dynamics and the texts each in one row.
//! - Tempo above the top staff, left-aligned with the time signature, else with the top staff's
//!   head or rest at the bar's first moment, never a later head, since the tempo holds from the
//!   bar's start [lit]: "Andante (♩ = 72)", the word bold as the instruction, the metronome mark
//!   in regular weight and in brackets after a word as its closer measure, without them alone
//!   ("♩ = 96"); a word alone stands where the whole mark would ("Andante", no brackets). A range
//!   reads "♩ = 60 – 70", the en dash set apart by the narrowest space the text font has
//!   ([`range_space`]).
//!   Rehearsal marks: bold letters (I left out) in a box, centred on the bar line [lit]; section
//!   labels left-aligned at it, as they name what starts there. At the end of a line the line
//!   gives them room
//!   ([`line_end_reach`], `breaking::line_tail`), and the rows of dynamics and texts too (the
//!   words of `cresc.` and `dim.`, the marks of whole-bar rests included), so they end by the
//!   staff lines and never move left of their anchors; no item of a row
//!   moves right into that room ([`NUDGE`]).
//! - Pedal: "Ped." at a depression, then a line with a notch at every change of pedal and a
//!   hook at the release, one baseline per system (the bracket shows the exact points of
//!   change, which a "Ped. *" pair per change cannot; Dorico's default style). From the piano's
//!   pedal stream, and from `\sustainOn` / `\sustainOff` on the notes of any other voice, below
//!   that voice's staff.
//! - Part labels of a combined pair ([`crate::combine`]): "a2", "1." and "2." in bold upright
//!   text at the text size, left-aligned at their note, in the texts lane above the staff
//!   (bold, as they say who plays, apart from the regular and italic texts); they get rods like
//!   other texts, so they never overlap.
//! - Equal dynamics (same text) of the voices of one staff side are drawn once when they share
//!   the exact moment (measure, onset, grace column), on every staff, combined or not (two side
//!   by side would read as one, `f f` as `ff`); dynamics
//!   of different moments are all drawn, rows keep them apart. The drawn twin stands in for the
//!   other: a spanner ending there
//!   ends before it, one or a text starting there starts after it in a chain of its own. A hairpin
//!   or spelled-out crescendo equal in two voices of one lane (kind, start and end in time; one
//!   that nothing ends equals only another such) is drawn once; on a combined staff one that
//!   ends at a hidden twin ends where the printed twin's would, and one with no dynamic of its
//!   own drawn at its end (a `\!` alone) ends before the other player's dynamic or new spanner
//!   there. The lanes place a dynamic drawn as one glyph by its letters
//!   ([`dynamic_letter_boxes`]), so rows may interleave where the letters leave room.

use std::collections::{BTreeMap, HashMap, HashSet};

use ariolos_score::frac::Frac;

use crate::dump::item_bounds;
use crate::font::{Anchor, Font};
use crate::ir::{
    BarMark, BarMarkAlign, BarMarkContent, BarMarkEdge, BarMarkSide, BreathKind, Event, EventKind,
    GroupKind, Mark, PartLabel, Piece, RehearsalMark, Side, Tempo, TempoRate, TextRun,
    TextSpanKind,
};
use crate::notation::Dir;
use crate::pdf::text_width_em;
use crate::text;
use crate::scene::{Addr, EventPart, Item, MeasurePart, Rect, Role, Shape, Target, TextAnchor, TextStyle};
use crate::smufl;

use super::breaking::ReachFrom;
use super::columns::{MeasureColumns, NoteLayout};
use super::frac_f64;
use super::system::translate;
use super::view::{PlacedNote, SystemView};
use super::pages::WRAP_SKIP;
use super::outside::{out_range, place_lane, y_of, LaneItem, LaneStyle, Outline, Placed};
use super::spacing::{bar_width, time_glyphs, MeasureSpacing, BAR_NOTE_MIN, CHANGE_TAIL_TIME, GIVE_FORCE, HEADER_TAIL_TIME};

/// How far a dynamic or a text may move right to stay in its row (about half a dynamic), at
/// most up to the room kept at the line's end ([`LINE_END_PAD`] before the staff lines end).
const NUDGE: f32 = 1.0;

// ---- scripts

/// Head (or stem end) to the nearest script, and any ink to a script: white that keeps the
/// script off the head, near enough that it reads with its note.
const SCRIPT_PAD: f32 = 0.2;
/// Between two scripts on one note.
const SCRIPT_GAP: f32 = 0.25;
/// White between two ornaments or fermatas of neighbouring notes side by side at one height:
/// about half a wave of a trill's zigzag (0.9 sp in both fonts), so two never run together or
/// read as one longer ornament (`\prall \prall` as `\prallprall`); the exact value: reason
/// open.
const ORNAMENT_GAP: f32 = 0.5;
/// White between an ornament or fermata and a bar line, at least: as a dynamic keeps from one
/// where bar lines run through its row ([`DYNAMIC_BAR_PAD`]), so the line never strikes it.
const SCRIPT_BAR_PAD: f32 = 0.3;
/// Least distance of a script that stays outside the staff from the outer line: clear of the
/// line, and close, which keeps the script with its note.
const SCRIPT_STAFF_PAD: f32 = 0.35;
const SCRIPT_HPAD: f32 = 0.1;
/// Where ink beside a mark (the next note's sign in a squeezed line) would push it outward by
/// more than [`ASIDE_PUSH`], over that ink and away from its note, the mark steps aside by at
/// most [`ASIDE_MAX`] instead, in steps of [`ASIDE_STEP`]: too little to see, and it keeps its
/// place at the note.
const ASIDE_PUSH: f32 = 1.0;
const ASIDE_MAX: f32 = 0.25;
const ASIDE_STEP: f32 = 0.05;
/// White between the ink of a finger change's digits and its dash, at full size: tight, so
/// digits and dash read as one change.
const FINGER_DASH_GAP: f32 = 0.08;
/// Least white beside a finger change on its baseline, against any other fingering: about what
/// its dash takes with the gaps around it, or neighbours read as one string ("5-41-2").
const FINGER_CHANGE_HPAD: f32 = 0.5;
/// Least white between a finger change and a bar line in the gap between staves.
const FINGER_BAR_PAD: f32 = 0.3;
/// White between a dynamic and a bar line drawn through the gap it stands in (staves joined by
/// a brace or bracket).
const DYNAMIC_BAR_PAD: f32 = 0.3;

// ---- dynamics, hairpins, texts

/// White between two dynamics of one note, ink to ink (`\\f\\p` drawn "f p"): nearer than two
/// dynamics of a row ([`DYNAMICS`]), as both belong to the one note, yet clear, so the two never
/// touch or read as the one dynamic "fp" (reason for the value open).
const ONE_NOTE_GAP: f32 = 0.4;
/// Gap between a hairpin and a dynamic or bar line at its ends: the white two dynamics of a
/// row keep ([`DYNAMICS`]), so hairpin and dynamic read apart yet as one row.
const HAIRPIN_GAP: f32 = 0.6;
/// White above or below a hairpin that goes on past another voice's dynamic of another row
/// ([`Stage::lengthen`]): two thirds of what the rows keep, as the ascender of an "ff" reaches
/// into that.
const PASS_PAD: f32 = 0.4;
/// Opening of a hairpin: 0.75 to 1 space, Gould [lit]; short hairpins open less. LilyPond
/// opens 1.33 (measured), which looks heavy next to the dynamics' x-height of 1.1.
const HAIRPIN_OPEN_MIN: f32 = 0.75;
const HAIRPIN_OPEN_MAX: f32 = 1.0;
/// Shortest hairpin drawn.
const HAIRPIN_MIN_LEN: f32 = 1.5;
/// Expression and technique text, em in sp: 11 pt at a 20 pt staff (2.2 sp), LilyPond's
/// default text size.
const TEXT_SIZE: f32 = 2.2;
/// Dashes of a spelled-out crescendo: dash and period along the line, thickness.
const DASH: f32 = 0.5;
const DASH_PERIOD: f32 = 1.5;
const DASH_WIDTH: f32 = 0.12;

// ---- tempo, rehearsal marks

/// Tempo marks at the text size ([`TEXT_SIZE`]), like the other texts of the page; the word
/// bold, the metronome mark regular (module rules).
const TEMPO_SIZE: f32 = 2.2;
/// The note of a metronome mark: a full-size note (`metNote*`; Emmentaler's drawn as LilyPond
/// draws it, stem 3 sp) at 2^(-1/6), a little smaller than a note of the staff, as it stands in
/// a line of text; the exact scale: reason open.
const METRONOME_SCALE: f32 = 0.890_899;
/// From a metronome note's head to its dot, at full size; after a flag the dot follows the
/// flag. Reason for the values open.
const METRONOME_DOT_GAP: f32 = 0.44;
const METRONOME_FLAG_DOT_GAP: f32 = 0.17;
/// Rehearsal letters, bold: larger than the texts, so they are found at a glance; the box adds
/// weight, so the letter need not be larger still.
const MARK_SIZE: f32 = 2.5;
/// White between a rehearsal letter's ink and its box.
const MARK_BOX_PAD: f32 = 0.35;
/// Section labels: 2.2 * 2^(1.5/6), regular: larger than the texts, so a section's name stands
/// out; the step is LilyPond's default (`SectionLabel.font-size` 1.5).
const LABEL_SIZE: f32 = 2.616_5;

// ---- pedal

/// "Ped." is Bravura's `keyboardPedalPed` (4.1 x 2.2 sp at full size), drawn at 0.85
/// (3.5 x 1.9 sp); reason open.
const PED_SCALE: f32 = 0.85;
/// Height of the release hook and of a change notch above the pedal line (LilyPond's
/// `PianoPedalBracket.edge-height`).
const PED_HOOK: f32 = 1.0;
/// Half width of a change notch.
const PED_NOTCH: f32 = 0.45;

/// Dynamics, hairpins and expression text: their ink 0.6 from the staff lines and from all
/// other ink, the ascender of an f included (clear of the notes, near enough to read with
/// them; the exact value: reason open); a row
/// changes height only when that saves more than 3 sp of distance (weight 1, beta 3). Two
/// dynamics in one row keep 0.6 apart, three times the white between the
/// letters of one (Bravura), so "mp ff" never reads as one word.
const DYNAMICS: LaneStyle = LaneStyle { pad: 0.6, staff_pad: 0.6, hpad: 0.1, gap: 0.6, weight: 1.0, beta: 3.0, apart: 0.0 };
/// Texts: 0.5 from other ink and 0.75 from the staff lines (reason open). Texts in one row
/// keep 1 sp apart, twice a word space at this size, so two texts never read as one phrase.
const TEXTS: LaneStyle = LaneStyle { pad: 0.5, staff_pad: 0.75, hpad: 0.3, gap: TEXT_GAP, weight: 1.0, beta: 3.0, apart: 0.0 };
/// Pedal: one baseline per system.
const PEDAL: LaneStyle = LaneStyle { pad: 0.6, staff_pad: 1.0, hpad: 0.3, gap: 0.3, weight: 1.0, beta: f32::INFINITY, apart: 0.0 };
/// Tempo marks: their ink 0.46 from other ink and 0.8 from the outer staff line (reason open).
/// Few per system and each tied to its bar line, so a row changes height already when that
/// brings a mark 1 sp nearer. Two marks in one row keep 1 sp apart; where a word of one comes
/// nearer than [`TEMPO_APART`] to the other, the later stands above, never beside it at its
/// height. Two metronome marks may stand nearer side by side: each starts with its note.
const TEMPO: LaneStyle = LaneStyle { pad: 0.46, staff_pad: 0.8, hpad: 0.1, gap: 1.0, weight: 1.0, beta: 1.0, apart: TEMPO_APART };
/// Least white between a tempo's words and another tempo mark side by side at one height:
/// more than the word space of their text (0.61 sp), at which they read as one phrase ("Meno
/// mosso a tempo", "Lento ♩ = 60"); the exact value: reason open.
const TEMPO_APART: f32 = 0.8;
/// Rehearsal marks and section labels: their ink 0.8 from the staff and from other ink
/// (reason open).
const SYSTEM_MARKS: LaneStyle = LaneStyle { pad: 0.8, staff_pad: 0.8, hpad: 0.1, gap: 1.0, weight: 1.0, beta: 1.0, apart: 0.0 };
/// Least white between two texts of one row.
const TEXT_GAP: f32 = 1.0;
/// Texts and signs at a bar line (`\textMark`, `\jump`, `\segnoMark` ...): their ink 0.8 from
/// the staff and from other ink, as the rehearsal marks keep. They belong to the bar line and
/// the whole system, not to a note, so they keep more white than a note's text (0.5), which
/// sets them apart from the notes' own texts. Beside other ink at their height, and between
/// two in one row, they keep [`TEXT_GAP`], as texts keep from each other, so a text at a bar
/// line never reads as one phrase with a text, dynamic or tempo beside it ("Allegro Solo");
/// the lanes after them keep the same from them ([`Stage::place`]).
const BAR_MARKS: LaneStyle = LaneStyle {
    pad: 0.8,
    staff_pad: 0.8,
    hpad: TEXT_GAP,
    gap: TEXT_GAP,
    weight: 1.0,
    beta: 1.0,
    apart: 0.0,
};
/// Segno and coda signs at a bar line: 0.75 of the glyph (Emmentaler's segno 2.25 sp high,
/// Bravura's 2.36), about the height of a boxed rehearsal letter (2.5 sp), so the signs a
/// player looks for when jumping weigh as much as the rehearsal marks; the full glyph (3 sp)
/// would outweigh the texts beside it. Checked in pictures at 300 dpi, at the default staff
/// size and a staff space of 2.6 mm, both fonts: the sign keeps its dots and strokes apart and
/// stands as tall as the box of the rehearsal letter above it (`m8/segno-with-label.ly`).
const SIGN_SCALE: f32 = 0.75;
/// White between the two signs of a second segno or coda, at the sign's size: less than the
/// white inside one sign, so the two read as one mark.
const SIGN_GAP: f32 = 0.2;

// ---- glyphs that `smufl.rs` does not list (code points from SMuFL's glyphnames.json,
// checked against the font metadata by `tests::local_glyphs_match_the_font`)
/// `fingering0` to `fingering5` follow in order; `fingering6` to `fingering9` start at
/// `FINGERING_6` (SMuFL added them later).
const FINGERING_0: u32 = 0xED10;
const FINGERING_6: u32 = 0xED24;
const FINGERING_DASH: u32 = 0xED22;
const MET_NOTE_DOUBLE_WHOLE: u32 = 0xECA0;
const MET_NOTE_WHOLE: u32 = 0xECA2;
const MET_NOTE_HALF_UP: u32 = 0xECA3;
const MET_NOTE_QUARTER_UP: u32 = 0xECA5;
const MET_NOTE_8TH_UP: u32 = 0xECA7;
const MET_NOTE_16TH_UP: u32 = 0xECA9;
const MET_NOTE_32ND_UP: u32 = 0xECAB;
const MET_NOTE_64TH_UP: u32 = 0xECAD;
const MET_NOTE_128TH_UP: u32 = 0xECAF;
const MET_AUGMENTATION_DOT: u32 = 0xECB7;

/// Every glyph above with its SMuFL name, for the font test.
pub const LOCAL_GLYPHS: &[(&str, u32)] = &[
    ("fingering0", FINGERING_0),
    ("fingering5", FINGERING_0 + 5),
    ("fingering6", FINGERING_6),
    ("fingering9", FINGERING_6 + 3),
    ("fingeringSubstitutionDash", FINGERING_DASH),
    ("metNoteDoubleWhole", MET_NOTE_DOUBLE_WHOLE),
    ("metNoteWhole", MET_NOTE_WHOLE),
    ("metNoteHalfUp", MET_NOTE_HALF_UP),
    ("metNoteQuarterUp", MET_NOTE_QUARTER_UP),
    ("metNote8thUp", MET_NOTE_8TH_UP),
    ("metNote16thUp", MET_NOTE_16TH_UP),
    ("metNote32ndUp", MET_NOTE_32ND_UP),
    ("metNote64thUp", MET_NOTE_64TH_UP),
    ("metNote128thUp", MET_NOTE_128TH_UP),
    ("metAugmentationDot", MET_AUGMENTATION_DOT),
];

/// Where a script may stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Inside the staff too, centred in a space (staccato, tenuto).
    Space,
    /// Outside the staff lines only.
    Outside,
}

/// The side a script takes when the source does not force one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// Opposite the stem (the notehead side).
    Head,
    /// Above.
    Above,
}

/// A script by its LilyPond name: glyphs above and below, where it may stand, its default
/// side and its stacking rank (0 nearest the note).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptDef {
    pub above: u32,
    pub below: u32,
    pub fit: Fit,
    pub home: Home,
    pub rank: u8,
}

// Stacking ranks, nearest first: the marks of the attack and the length nearest the head,
// those that hold over the whole note outermost (module rules).
const RANK_STACCATO: u8 = 0;
const RANK_TENUTO: u8 = 1;
const RANK_ACCENT: u8 = 2;
const RANK_BOWING: u8 = 3;
const RANK_FINGERING: u8 = 4;
const RANK_ORNAMENT: u8 = 5;
const RANK_FERMATA: u8 = 6;

/// A row of [`SCRIPTS`].
const fn def(above: u32, below: u32, fit: Fit, home: Home, rank: u8) -> ScriptDef {
    ScriptDef { above, below, fit, home, rank }
}

/// Every script drawn, by its LilyPond name.
const SCRIPTS: &[(&str, ScriptDef)] = {
    use smufl::*;
    &[
        ("staccato", def(ARTIC_STACCATO_ABOVE, ARTIC_STACCATO_BELOW, Fit::Space, Home::Head, RANK_STACCATO)),
        ("tenuto", def(ARTIC_TENUTO_ABOVE, ARTIC_TENUTO_BELOW, Fit::Space, Home::Head, RANK_TENUTO)),
        // `-!` as a wedge (Gould: wedge or stroke; why the wedge: reason open).
        (
            "staccatissimo",
            def(
                ARTIC_STACCATISSIMO_WEDGE_ABOVE,
                ARTIC_STACCATISSIMO_WEDGE_BELOW,
                Fit::Outside,
                Home::Head,
                RANK_STACCATO,
            ),
        ),
        // `-_`: a tenuto line over a staccato dot, too tall for a space.
        (
            "portato",
            def(ARTIC_TENUTO_STACCATO_ABOVE, ARTIC_TENUTO_STACCATO_BELOW, Fit::Outside, Home::Head, RANK_TENUTO),
        ),
        ("accent", def(ARTIC_ACCENT_ABOVE, ARTIC_ACCENT_BELOW, Fit::Outside, Home::Head, RANK_ACCENT)),
        ("marcato", def(ARTIC_MARCATO_ABOVE, ARTIC_MARCATO_BELOW, Fit::Outside, Home::Head, RANK_ACCENT)),
        // LilyPond's espressivo is a small "<>", SMuFL's soft accent.
        (
            "espressivo",
            def(
                ARTIC_SOFT_ACCENT_ABOVE,
                ARTIC_SOFT_ACCENT_BELOW,
                Fit::Outside,
                Home::Head,
                RANK_ACCENT,
            ),
        ),
        ("stopped", def(BRASS_MUTE_CLOSED, BRASS_MUTE_CLOSED, Fit::Outside, Home::Above, RANK_ACCENT)),
        ("open", def(BRASS_MUTE_OPEN, BRASS_MUTE_OPEN, Fit::Outside, Home::Above, RANK_ACCENT)),
        ("halfopen", def(BRASS_MUTE_HALF_CLOSED, BRASS_MUTE_HALF_CLOSED, Fit::Outside, Home::Above, RANK_ACCENT)),
        (
            "snappizzicato",
            def(
                PLUCKED_SNAP_PIZZICATO_ABOVE,
                PLUCKED_SNAP_PIZZICATO_BELOW,
                Fit::Outside,
                Home::Above,
                RANK_ACCENT,
            ),
        ),
        ("upbow", def(STRINGS_UP_BOW, STRINGS_UP_BOW, Fit::Outside, Home::Above, RANK_BOWING)),
        ("downbow", def(STRINGS_DOWN_BOW, STRINGS_DOWN_BOW, Fit::Outside, Home::Above, RANK_BOWING)),
        ("flageolet", def(STRINGS_HARMONIC, STRINGS_HARMONIC, Fit::Outside, Home::Above, RANK_BOWING)),
        ("thumb", def(STRINGS_THUMB_POSITION, STRINGS_THUMB_POSITION, Fit::Outside, Home::Above, RANK_BOWING)),
        ("trill", def(ORNAMENT_TRILL, ORNAMENT_TRILL, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("prall", def(ORNAMENT_SHORT_TRILL, ORNAMENT_SHORT_TRILL, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("prallprall", def(ORNAMENT_TREMBLEMENT, ORNAMENT_TREMBLEMENT, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("mordent", def(ORNAMENT_MORDENT, ORNAMENT_MORDENT, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("turn", def(ORNAMENT_TURN, ORNAMENT_TURN, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("reverseturn", def(ORNAMENT_TURN_INVERTED, ORNAMENT_TURN_INVERTED, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("haydnturn", def(ORNAMENT_HAYDN, ORNAMENT_HAYDN, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        ("slashturn", def(ORNAMENT_TURN_SLASH, ORNAMENT_TURN_SLASH, Fit::Outside, Home::Above, RANK_ORNAMENT)),
        // The precomposed trills and mordents: LilyPond's names say where the hook or line
        // stands (`up`, `down`, `line` before the zigzag: from below, from above, a line;
        // after it: an end turning up or down), SMuFL's the Baroque ornament of that picture.
        (
            "lineprall",
            def(ORNAMENT_PRECOMP_APPOGG_TRILL, ORNAMENT_PRECOMP_APPOGG_TRILL, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        (
            "upprall",
            def(ORNAMENT_PRECOMP_SLIDE_TRILL_DANGLEBERT, ORNAMENT_PRECOMP_SLIDE_TRILL_DANGLEBERT, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        (
            "downprall",
            def(ORNAMENT_PRECOMP_MORDENT_UPPER_PREFIX, ORNAMENT_PRECOMP_MORDENT_UPPER_PREFIX, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        (
            "upmordent",
            def(ORNAMENT_PRECOMP_SLIDE_TRILL_BACH, ORNAMENT_PRECOMP_SLIDE_TRILL_BACH, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        (
            "downmordent",
            def(
                ORNAMENT_PRECOMP_INVERTED_MORDENT_UPPER_PREFIX,
                ORNAMENT_PRECOMP_INVERTED_MORDENT_UPPER_PREFIX,
                Fit::Outside,
                Home::Above,
                RANK_ORNAMENT,
            ),
        ),
        (
            "prallup",
            def(ORNAMENT_PRECOMP_TRILL_SUFFIX_DANDRIEU, ORNAMENT_PRECOMP_TRILL_SUFFIX_DANDRIEU, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        (
            "pralldown",
            def(ORNAMENT_PRECOMP_TRILL_LOWER_SUFFIX, ORNAMENT_PRECOMP_TRILL_LOWER_SUFFIX, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        (
            "prallmordent",
            def(ORNAMENT_PRECOMP_TRILL_WITH_MORDENT, ORNAMENT_PRECOMP_TRILL_WITH_MORDENT, Fit::Outside, Home::Above, RANK_ORNAMENT),
        ),
        ("segno", def(SEGNO, SEGNO, Fit::Outside, Home::Above, RANK_FERMATA)),
        ("coda", def(CODA, CODA, Fit::Outside, Home::Above, RANK_FERMATA)),
        ("varcoda", def(CODA_SQUARE, CODA_SQUARE, Fit::Outside, Home::Above, RANK_FERMATA)),
        ("fermata", def(FERMATA_ABOVE, FERMATA_BELOW, Fit::Outside, Home::Above, RANK_FERMATA)),
        ("shortfermata", def(FERMATA_SHORT_ABOVE, FERMATA_SHORT_BELOW, Fit::Outside, Home::Above, RANK_FERMATA)),
        ("longfermata", def(FERMATA_LONG_ABOVE, FERMATA_LONG_BELOW, Fit::Outside, Home::Above, RANK_FERMATA)),
        (
            "verylongfermata",
            def(FERMATA_VERY_LONG_ABOVE, FERMATA_VERY_LONG_BELOW, Fit::Outside, Home::Above, RANK_FERMATA),
        ),
        (
            "veryshortfermata",
            def(FERMATA_VERY_SHORT_ABOVE, FERMATA_VERY_SHORT_BELOW, Fit::Outside, Home::Above, RANK_FERMATA),
        ),
        (
            "henzeshortfermata",
            def(FERMATA_SHORT_HENZE_ABOVE, FERMATA_SHORT_HENZE_BELOW, Fit::Outside, Home::Above, RANK_FERMATA),
        ),
        (
            "henzelongfermata",
            def(FERMATA_LONG_HENZE_ABOVE, FERMATA_LONG_HENZE_BELOW, Fit::Outside, Home::Above, RANK_FERMATA),
        ),
    ]
};

const SCRIPT_NAMES: [&str; SCRIPTS.len()] = crate::table_names(SCRIPTS);

/// The script of a LilyPond articulation name; `None` for names without a glyph here.
pub fn script_def(name: &str) -> Option<ScriptDef> {
    SCRIPTS.iter().find(|(n, _)| *n == name).map(|&(_, d)| d)
}

/// The script names [`script_def`] draws, for the gate's closed list of articulations.
pub fn script_names() -> &'static [&'static str] {
    &SCRIPT_NAMES
}

/// Every dynamic the font has as one glyph, by its name.
const DYNAMIC_GLYPHS: &[(&str, u32)] = {
    use smufl::*;
    &[
        ("p", DYNAMIC_PIANO),
        ("pp", DYNAMIC_PP),
        ("ppp", DYNAMIC_PPP),
        ("pppp", DYNAMIC_PPPP),
        ("ppppp", DYNAMIC_PPPPP),
        ("mp", DYNAMIC_MP),
        ("mf", DYNAMIC_MF),
        ("f", DYNAMIC_FORTE),
        ("ff", DYNAMIC_FF),
        ("fff", DYNAMIC_FFF),
        ("ffff", DYNAMIC_FFFF),
        ("fffff", DYNAMIC_FFFFF),
        ("fp", DYNAMIC_FORTE_PIANO),
        ("pf", DYNAMIC_PF),
        ("sf", DYNAMIC_SFORZANDO_1),
        ("sfz", DYNAMIC_SFORZATO),
        ("sfp", DYNAMIC_SFORZANDO_PIANO),
        ("sfpp", DYNAMIC_SFORZANDO_PIANISSIMO),
        ("sfzp", DYNAMIC_SFORZATO_PIANO),
        ("sffz", DYNAMIC_SFORZATO_FF),
        ("fz", DYNAMIC_FORZANDO),
        ("rf", DYNAMIC_RINFORZANDO_1),
        ("rfz", DYNAMIC_RINFORZANDO_2),
        ("n", DYNAMIC_NIENTE),
    ]
};

/// LilyPond's dynamics that SMuFL has no one glyph for (`\sp`, `\spp`, `\sff`), drawn letter
/// by letter with the font's spacing of each pair ([`letter_kern`]).
const LETTER_DYNAMICS: &[&str] = &["sff", "sp", "spp"];

const DYNAMIC_NAMES: [&str; DYNAMIC_GLYPHS.len() + LETTER_DYNAMICS.len()] = {
    let glyphs: [&str; DYNAMIC_GLYPHS.len()] = crate::table_names(DYNAMIC_GLYPHS);
    let mut out = [""; DYNAMIC_GLYPHS.len() + LETTER_DYNAMICS.len()];
    let mut i = 0;
    while i < out.len() {
        out[i] = if i < glyphs.len() { glyphs[i] } else { LETTER_DYNAMICS[i - glyphs.len()] };
        i += 1;
    }
    out
};

/// The SMuFL glyph of a dynamic, when the font has it as one glyph.
pub fn dynamic_glyph(s: &str) -> Option<u32> {
    DYNAMIC_GLYPHS.iter().find(|(n, _)| *n == s).map(|&(_, code)| code)
}

/// The dynamics drawn: those of [`dynamic_glyph`] as one glyph, the others letter by letter;
/// the gate's closed list of dynamics.
pub fn dynamic_names() -> &'static [&'static str] {
    &DYNAMIC_NAMES
}

/// The letters of a dynamic drawn letter by letter, each glyph with its x from the dynamic's
/// left origin, and the advance of the whole: the font's advances with its spacing of each
/// pair ([`letter_kern`]).
fn dynamic_letters(font: &Font, s: &str) -> (Vec<(u32, f32)>, f32) {
    let mut out = Vec::new();
    let mut x = 0.0;
    let mut prev: Option<u32> = None;
    for c in s.chars().filter_map(dynamic_letter) {
        if let Some(p) = prev {
            x += letter_kern(font, p, c);
        }
        out.push((c, x));
        x += font.advance(c);
        prev = Some(c);
    }
    (out, x)
}

/// The spacing a font gives two dynamic letters `a` and `b` beyond their advances: its own
/// kerning of the pair where its metadata has one (Emmentaler's, LilyPond's `s` `p` 0.348),
/// else as its two-letter glyph of the pair sets them (Bravura's `ff` -0.476), else none. So a
/// dynamic drawn letter by letter is set as tight as the font sets its letters elsewhere.
fn letter_kern(font: &Font, a: u32, b: u32) -> f32 {
    if let Some(k) = font.kerning(a, b) {
        return k;
    }
    let (Some(x), Some(y)) = (dynamic_of_letter(a), dynamic_of_letter(b)) else { return 0.0 };
    let pair: String = [x, y].iter().collect();
    dynamic_glyph(&pair).filter(|&g| font.has_glyph(g)).map_or(0.0, |g| font.advance(g) - font.advance(a) - font.advance(b))
}

/// Width of a dynamic drawn letter by letter (its advance); `None` for one drawn as one glyph or
/// not drawn.
pub(crate) fn letter_dynamic_width(font: &Font, s: &str) -> Option<f32> {
    LETTER_DYNAMICS.contains(&s).then(|| dynamic_letters(font, s).1)
}

/// The dynamic a glyph of [`dynamic_glyph`] stands for.
pub fn dynamic_of_glyph(code: u32) -> Option<&'static str> {
    DYNAMIC_GLYPHS.iter().find(|&&(_, c)| c == code).map(|&(n, _)| n)
}

/// The letters of dynamic `s` drawn as its one glyph `code`, as boxes relative to the glyph's
/// origin: each letter's own box at its place along the glyph's advance, the pairs sharing the
/// kerning evenly (exact for Emmentaler's two-letter dynamics, set from the letters with the
/// font's kerning). Empty for a single letter, or when the letters do not add up to the glyph
/// (a font whose combined dynamics are drawn otherwise). The lanes place a dynamic by them
/// ([`Obj::boxes`]), and the checks judge it by them.
pub fn dynamic_letter_boxes(font: &Font, s: &str, code: u32) -> Vec<Rect> {
    let letters: Vec<u32> = s.chars().filter_map(dynamic_letter).collect();
    let Some(whole) = font.bbox(code) else { return Vec::new() };
    if letters.len() < 2 {
        return Vec::new();
    }
    let sum: f32 = letters.iter().map(|&c| font.advance(c)).sum();
    let kern = (font.advance(code) - sum) / (letters.len() - 1) as f32;
    let mut x = 0.0;
    let mut out = Vec::new();
    for &c in &letters {
        let Some(b) = font.bbox(c) else { return Vec::new() };
        out.push(b.translate(x, 0.0));
        x += font.advance(c) + kern;
    }
    let union = out.iter().skip(1).fold(out[0], |a, b| a.union(b));
    let fits = (union.x0 - whole.x0).abs() < 0.1 && (union.x1 - whole.x1).abs() < 0.1 && (union.y0 - whole.y0).abs() < 0.1 && (union.y1 - whole.y1).abs() < 0.1;
    if fits {
        out
    } else {
        Vec::new()
    }
}

/// Glyph of one dynamic letter, for dynamics the font has no single glyph for.
fn dynamic_letter(c: char) -> Option<u32> {
    use smufl::*;
    Some(match c {
        'p' => DYNAMIC_PIANO,
        'm' => DYNAMIC_MEZZO,
        'f' => DYNAMIC_FORTE,
        'r' => DYNAMIC_RINFORZANDO,
        's' => DYNAMIC_SFORZANDO,
        'z' => DYNAMIC_Z,
        'n' => DYNAMIC_NIENTE,
        _ => return None,
    })
}

/// The letter a glyph of [`dynamic_letter`] draws.
fn dynamic_of_letter(code: u32) -> Option<char> {
    "pmfrszn".chars().find(|&c| dynamic_letter(c) == Some(code))
}

/// Rehearsal mark `n` (1-based) as letters: A to Z without I (it reads as 1 or J), then
/// doubled letters AA, BB, ... [lit].
pub fn rehearsal_letters(n: u32) -> String {
    const ABC: &[u8] = b"ABCDEFGHJKLMNOPQRSTUVWXYZ";
    let n = n.max(1) as usize - 1;
    let c = ABC[n % ABC.len()] as char;
    std::iter::repeat_n(c, n / ABC.len() + 1).collect()
}

/// The glyph of a fingering digit (0 to 9; larger values show 9).
fn fingering_glyph(d: u8) -> u32 {
    match d.min(9) {
        d @ 0..=5 => FINGERING_0 + u32::from(d),
        d => FINGERING_6 + u32::from(d - 6),
    }
}

/// The glyphs of a fingering with the x of their origins at `scale`: one digit, or the digits of
/// a finger change with dashes between them, each [`FINGER_DASH_GAP`] from the ink before it.
fn finger_parts(mut bbox: impl FnMut(u32) -> Option<Rect>, fingers: &[u8], scale: f32) -> Vec<(u32, f32)> {
    let mut parts = Vec::new();
    let mut ink_end = None;
    let codes = fingers.iter().enumerate().flat_map(|(i, &f)| (i > 0).then_some(FINGERING_DASH).into_iter().chain([fingering_glyph(f)]));
    for code in codes {
        let b = bbox(code).unwrap_or_default();
        let x = ink_end.map_or(0.0, |e: f32| e + FINGER_DASH_GAP * scale - b.x0 * scale);
        ink_end = Some(x + b.x1 * scale);
        parts.push((code, x));
    }
    parts
}

/// The box of a script's glyphs at their scale, around its first origin.
fn parts_box(mut bbox: impl FnMut(u32) -> Option<Rect>, parts: &[(u32, f32)], scale: f32) -> Option<Rect> {
    parts
        .iter()
        .filter_map(|&(code, dx)| {
            let b = bbox(code)?;
            Some(Rect::new(b.x0 * scale, b.y0 * scale, b.x1 * scale, b.y1 * scale).translate(dx, 0.0))
        })
        .reduce(|u, r| u.union(&r))
}

/// The metronome note of a beat unit (written duration base, -1 breve .. 7 128th).
fn metronome_note(base: i8) -> u32 {
    match base {
        i8::MIN..=-1 => MET_NOTE_DOUBLE_WHOLE,
        0 => MET_NOTE_WHOLE,
        1 => MET_NOTE_HALF_UP,
        2 => MET_NOTE_QUARTER_UP,
        3 => MET_NOTE_8TH_UP,
        4 => MET_NOTE_16TH_UP,
        5 => MET_NOTE_32ND_UP,
        6 => MET_NOTE_64TH_UP,
        _ => MET_NOTE_128TH_UP,
    }
}

/// The notehead of a metronome note's beat unit, whose width places its dot.
fn metronome_head(base: i8) -> u32 {
    match base {
        i8::MIN..=-1 => smufl::NOTEHEAD_DOUBLE_WHOLE,
        0 => smufl::NOTEHEAD_WHOLE,
        1 => smufl::NOTEHEAD_HALF,
        _ => smufl::NOTEHEAD_BLACK,
    }
}

fn span_word(kind: TextSpanKind) -> &'static str {
    match kind {
        TextSpanKind::Cresc => "cresc.",
        TextSpanKind::Dim => "dim.",
        TextSpanKind::Decresc => "decresc.",
    }
}

/// The side dynamics of a voice take in measure `k`: below, except on a staff with lyrics,
/// where they go above so they never meet the words (vocal music [lit]; LilyPond puts them
/// between notes and words and pushes the words down), and the upper voice of two parts
/// sharing a staff outside a piano, whose dynamics go above while the lower part is written in
/// that measure (notes or rests; spacers do not count): Gould [lit]. A melody alone on its
/// staff keeps its dynamics below even under `\voiceOne`.
pub fn dynamics_side(piece: &Piece, voice: usize, k: usize) -> Dir {
    let Some(v) = piece.voices.get(voice) else { return Dir::Down };
    if piece.lyrics.iter().any(|l| l.staff == v.staff) {
        return Dir::Up;
    }
    if !matches!(v.role, Some(1) | Some(3)) {
        return Dir::Down;
    }
    let in_brace = piece.groups.iter().any(|g| g.kind == GroupKind::Brace && g.first <= v.staff && v.staff <= g.last);
    let Some(m) = piece.measures.get(k) else { return Dir::Down };
    let lower_part = m.voices.iter().any(|vm| {
        piece.voices.get(vm.voice).is_some_and(|o| o.staff == v.staff && !o.pedal && matches!(o.role, Some(2) | Some(4)))
            && vm.events.iter().any(|e| !matches!(e.kind, EventKind::Spacer))
    });
    if !in_brace && lower_part {
        Dir::Up
    } else {
        Dir::Down
    }
}

/// The side of the head, for a note whose stem runs to a beam over both staves of a piano and
/// that has `room` steps free there ([`NoteLayout::head_room`]): on the other side its marks
/// would meet that beam.
fn head_side(n: &NoteLayout, room: i32) -> Option<Dir> {
    n.stem.filter(|_| n.head_room.is_some_and(|r| r >= room)).map(|s| opposite(s.dir))
}

/// The steps an articulation needs between its head and the note of another voice.
const SCRIPT_ROOM: i32 = 6;

/// The side of a fingering: forced, else the voice's side, else [`fingering_side`].
fn fingering_dir(piece: &Piece, n: &NoteLayout, side: Side) -> Dir {
    match side {
        Side::Above => Dir::Up,
        Side::Below => Dir::Down,
        // Fingerings stand outside the staff: another voice's note there would seem to own them.
        Side::Auto => head_side(n, i32::MAX).or(n.voice_dir).unwrap_or_else(|| fingering_side(piece, n.hand)),
    }
}

/// Fingerings go below on the lowest staff of a piano (left hand), above elsewhere [lit].
fn fingering_side(piece: &Piece, staff: usize) -> Dir {
    let lowest = piece.groups.iter().any(|g| g.kind == GroupKind::Brace && g.last > g.first && g.last == staff);
    if lowest {
        Dir::Down
    } else {
        Dir::Up
    }
}

/// Where a script stands among those of its rank on `side`, nearest first, by pitch, so the top
/// number belongs to the top note on both sides (above the lowest's first, below the highest's):
/// a chord member's fingering by its head; a fingering of the whole chord or note, and any other
/// script, by the note's outermost head on that side, after the members there. The fingerings
/// of the voices of one moment on a staff stack together in this order ([`Stage::scripts`]).
fn finger_key(n: &PlacedNote, head: Option<u16>, side: Dir) -> (i32, u8, i8) {
    let sign: i8 = if side == Dir::Up { 1 } else { -1 };
    if let Some(h) = head.and_then(|k| n.note.heads.iter().find(|h| h.index == usize::from(k))) {
        return (i32::from(sign) * h.pos, 0, sign * h.alter);
    }
    let pos = n.note.heads.iter().map(|h| i32::from(sign) * h.pos).max();
    let pos = pos.or(n.note.rest.map(|r| i32::from(sign) * r.pos)).unwrap_or(0);
    (pos, 1, 0)
}

fn opposite(d: Dir) -> Dir {
    match d {
        Dir::Up => Dir::Down,
        Dir::Down => Dir::Up,
    }
}

/// Moves a staff y to the centre of the next space outward when it lies inside the staff
/// (between the outer spaces), so a staccato or tenuto never sits on a line.
pub fn snap_to_space(y: f32, top: f32, bottom: f32, side: Dir) -> f32 {
    const EPS: f32 = 1e-3;
    if y <= top - 0.5 + EPS || y >= bottom + 0.5 - EPS {
        return y;
    }
    let k = y - top - 0.5;
    let k = match side {
        Dir::Down => (k - EPS).ceil(),
        Dir::Up => (k + EPS).floor(),
    };
    top + 0.5 + k
}

/// Hairpin opening for a length.
pub fn hairpin_opening(len: f32) -> f32 {
    (HAIRPIN_OPEN_MIN + (len - 3.0) * (HAIRPIN_OPEN_MAX - HAIRPIN_OPEN_MIN) / 3.0).clamp(HAIRPIN_OPEN_MIN, HAIRPIN_OPEN_MAX)
}

// ------------------------------------------------------------------------------------------
// The stage
// ------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LaneKind {
    Dynamics,
    Texts,
    Pedal,
    Tempo,
    Marks,
    /// Texts at a bar line ([`Stage::bar_marks`]), by their rank among the texts at one edge
    /// of one measure on their side: each rank is placed after the one before, so it stands
    /// outside it, the first written nearest the staff.
    BarText(u8),
    /// Segno and coda signs at a bar line, ranked as [`LaneKind::BarText`].
    Signs(u8),
}

/// Shapes with their role, element and address.
type Shapes = Vec<(Shape, Role, Option<u32>, Addr)>;

/// One object of a lane: shapes relative to its baseline (y = 0).
struct Obj {
    shapes: Shapes,
    chain: usize,
    /// Near extent against the staff, when not the shapes' own ink.
    staff_near: Option<f32>,
    /// How far it may move right to keep its row ([`LaneItem::nudge`]).
    nudge: f32,
    /// Boxes the placement sees instead of the shapes' box, relative to the baseline like the
    /// shapes: the letters of a dynamic drawn as one glyph, so an "mf" under a stem keeps its
    /// padding to the low m rather than to a box reaching up to the f's ascender. Empty: the
    /// shapes' own box.
    boxes: Vec<Rect>,
    /// Where a hairpin that stops short for another voice's dynamic would end without it: once
    /// the rows are placed it goes on to there, as far as nothing stands at its height
    /// ([`Stage::lengthen`]).
    whole: Option<f32>,
}

impl Obj {
    fn new(shapes: Shapes, chain: usize, nudge: f32) -> Obj {
        Obj { shapes, chain, staff_near: None, nudge, boxes: Vec::new(), whole: None }
    }
}

struct Lane {
    staff: usize,
    side: Dir,
    kind: LaneKind,
    objs: Vec<Obj>,
    /// Dynamics drawn so far, to print one where two voices agree.
    dynamics: Vec<Drawn>,
    /// Spanners drawn so far, to print one where two voices agree.
    spans: Vec<SpanKey>,
}

/// A dynamic drawn in a lane: its text, moment, ink, chain and the piece voice whose it is.
struct Drawn {
    text: String,
    moment: Moment,
    x0: f32,
    x1: f32,
    chain: usize,
    voice: usize,
}

/// A moment of a measure: measure, onset and exact remaining grace time (zero for main notes).
type Moment = (usize, Frac, Frac);

/// A spanner by its kind, start and end in time, as the two players of a combined staff are
/// compared.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SpanKey {
    span: Span,
    /// Measure and onset of the event that starts it.
    start: (usize, Frac),
    end: SpanEnd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum SpanEnd {
    /// At the event of this measure and onset.
    At(usize, Frac),
    /// At the system's end; `true` when it continues on the next line.
    LineEnd(bool),
    /// Nothing ends it: at the bar line of its own measure. Never equal to one that ends.
    Unended,
}

/// A hairpin or a spelled-out crescendo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Span {
    Hairpin { cresc: bool },
    Text(TextSpanKind),
}

fn span_of(m: &Mark) -> Option<Span> {
    match m {
        Mark::HairpinStart { crescendo } => Some(Span::Hairpin { cresc: *crescendo }),
        Mark::TextSpan { kind } => Some(Span::Text(*kind)),
        _ => None,
    }
}

/// A hairpin or spelled-out crescendo of the piece and the event that ends it ([`spanners`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spanner {
    pub voice: usize,
    /// The `<< \\ >>` branch it starts in ([`Event::sub`]; 0: the stream itself).
    pub branch: u8,
    pub span: Span,
    /// (measure, measure voice, event, mark) that starts it.
    pub start: (usize, usize, usize, usize),
    /// (measure, measure voice, event) that ends it; `None` when nothing does.
    pub end: Option<(usize, usize, usize)>,
}

/// Every hairpin and spelled-out crescendo of the piece paired with its end, per stream and per
/// `<< \\ >>` branch, in start order. An event with a dynamic, `\!` or a new spanner on branch
/// `s` ends branch `s`'s open spanner; in a branch with none of its own, the stream's (a branch
/// may end what the stream started); on the stream itself (`s` 0), every open one (the stream's
/// next mark ends what the branches left open). A branch never ends a sibling's. Then the
/// event's last start opens on branch `s`. Pedal streams have none.
pub fn spanners(piece: &Piece) -> Vec<Spanner> {
    let mut out: Vec<Spanner> = Vec::new();
    let mut open: Vec<Vec<(u8, usize)>> = vec![Vec::new(); piece.voices.len()];
    for (k, m) in piece.measures.iter().enumerate() {
        for (vi, vm) in m.voices.iter().enumerate() {
            if piece.voices.get(vm.voice).is_none_or(|v| v.pedal) {
                continue;
            }
            let open = &mut open[vm.voice];
            for ei in time_order(&vm.events) {
                let e = &vm.events[ei];
                if !e.marks.iter().any(spanner_mark) {
                    continue;
                }
                let own = open.iter().any(|o| o.0 == e.sub);
                open.retain(|&(b, i)| {
                    let ends = e.sub == 0 || if own { b == e.sub } else { b == 0 };
                    if ends {
                        out[i].end = Some((k, vi, ei));
                    }
                    !ends
                });
                if let Some(mi) = e.marks.iter().rposition(|m| span_of(m).is_some()) {
                    let Some(span) = span_of(&e.marks[mi]) else { continue };
                    open.push((e.sub, out.len()));
                    out.push(Spanner { voice: vm.voice, branch: e.sub, span, start: (k, vi, ei, mi), end: None });
                }
            }
        }
    }
    out
}

/// A hairpin or spelled-out crescendo waiting for its end.
#[derive(Debug, Clone)]
struct Open {
    span: Span,
    /// The lane it is drawn in: the side of its start.
    lane: usize,
    x: f32,
    chain: usize,
    element: Option<u32>,
    /// The mark that starts it.
    addr: Addr,
    measure: usize,
    /// Measure and onset of the event that starts it (on an earlier line when continued).
    at: (usize, Frac),
    /// Continues from the previous line.
    continued: bool,
    /// The event that ends it ([`spanners`]); `None`: nothing does, it stops at the bar line of
    /// its measure.
    end: Option<(usize, usize, usize)>,
    /// Where it would start without the expression texts of its note, and those texts' objects
    /// in its lane ([`Stage::span_obj`]).
    bare: f32,
    texts: Vec<usize>,
}

/// What a script of a note draws.
#[derive(Debug, Clone, Copy)]
enum Glyphs<'e> {
    /// One glyph, above and below.
    One(u32, u32),
    /// A fingering ([`finger_parts`]).
    Fingers(&'e [u8]),
}

/// A script of a note before stacking, sorted by rank, order and mark.
#[derive(Debug, Clone, Copy)]
struct NoteScript<'e> {
    rank: u8,
    /// Among the scripts of its rank on its side ([`finger_key`]).
    order: (i32, u8, i8),
    /// Its index in the event's marks.
    mark: usize,
    glyphs: Glyphs<'e>,
    fit: Fit,
    side: Dir,
}

/// The order of the scripts of a joint stack ([`Stage::stack_moment`]).
type ScriptKey = (u8, (i32, u8, i8), usize, usize);

/// Where a script is drawn: centre x, element and scale (its note's).
#[derive(Debug, Clone, Copy)]
struct At {
    cx: f32,
    element: Option<u32>,
    scale: f32,
}

/// A script to stack: its glyphs on one baseline with the x of each origin, one address.
#[derive(Debug, Clone)]
struct Script {
    parts: Vec<(u32, f32)>,
    fit: Fit,
    addr: Addr,
    fingering: bool,
    at: At,
}

impl Script {
    fn glyph(code: u32, fit: Fit, addr: Addr, at: At) -> Script {
        Script { parts: vec![(code, 0.0)], fit, addr, fingering: false, at }
    }

    fn is_change(&self) -> bool {
        self.fingering && self.parts.len() > 1
    }
}

/// Horizontal geometry of an event.
#[derive(Debug, Clone, Copy)]
struct Geom {
    /// Centre of the main heads (or the rest).
    cx: f32,
    left: f32,
    right: f32,
    element: Option<u32>,
}

/// The geometry of an event with nothing drawn (a spacer) at `x`: a black head's width there.
fn spacer_geom(x: f32, element: Option<u32>) -> Geom {
    Geom { cx: x + 0.59, left: x, right: x + 1.18, element }
}

/// Stem ends of an element, keyed `element` (upper end) and `element | DOWN_END` (lower end).
const DOWN_END: u32 = 0x8000_0000;

struct Stage<'v, 'a> {
    view: &'v SystemView<'a>,
    font: &'a Font,
    out: Vec<Item>,
    outlines: Vec<Outline>,
    /// Per staff, the boxes of the digits and of the finger changes drawn so far.
    digits: Vec<Outline>,
    changes: Vec<Outline>,
    /// (measure, measure voice, event) to its index in `view.notes`.
    notes: HashMap<(usize, usize, usize), usize>,
    /// Stem ends as drawn (beamed stems end at the beam): (x, y).
    stems: HashMap<u32, (f32, f32)>,
    lanes: Vec<Lane>,
    chains: usize,
    boxes: HashMap<u32, Option<Rect>>,
    /// Spacers moved for the hairpins on them ([`Stage::spread_spacers`]): (measure, measure
    /// voice, event) to x.
    spread: HashMap<(usize, usize, usize), f32>,
    /// The breath marks and caesuras drawn ([`Stage::breath_marks`]): staff and box.
    breaths: Vec<(usize, Rect)>,
}

/// Items to add to the system, each with its staff set, in staff coordinates.
pub fn draw(view: &SystemView) -> Vec<Item> {
    let ctx = view.ctx;
    let font = ctx.font;
    let staves = ctx.piece.staves.len().max(1);
    let mut st = Stage::new(view, (0..staves).map(|s| Outline::from_items(view.drawn.get(s).into_iter().flatten(), font)).collect());
    st.notes = view.notes.iter().enumerate().map(|(i, n)| ((n.measure, n.voice, n.event), i)).collect();
    for items in view.drawn {
        for it in items {
            if let (Role::Stem, Some(e), Shape::Line { x0, y0, y1, .. }) = (it.role, it.element, &it.shape) {
                st.stems.insert(e, (*x0, y0.min(*y1)));
                st.stems.insert(e | DOWN_END, (*x0, y0.max(*y1)));
            }
        }
    }

    st.breath_marks();
    st.scripts();
    st.measure_rest_scripts();
    st.trills();
    st.ottavas();
    st.spread = st.spread_spacers();
    for pv in 0..ctx.piece.voices.len() {
        if !ctx.piece.voices[pv].pedal {
            st.dynamics_and_texts(pv);
        }
        // The pedal stream, and `\sustainOn` / `\sustainOff` written on the notes of any
        // other voice: below that voice's staff, in the same style.
        st.pedal(pv);
    }
    st.part_labels();
    st.tempo_and_marks();
    st.bar_marks();

    // Lanes per staff, from the staff outward. Below: the bar texts outside the pedal (and the
    // lyrics, drawn before). Above, from the staff out: bar texts, which belong to the music
    // there like other texts; the tempo; the segno and coda signs; the rehearsal marks and
    // section labels outermost, as the marks a player looks for when finding a place (Gould:
    // tempo marks above everything but rehearsal marks). LilyPond's priorities give the same
    // order (TextMark 1250, MetronomeMark 1300, SegnoMark and CodaMark 1400, RehearsalMark 1500).
    let ranks = |signs: bool, side: Dir| -> Vec<(LaneKind, Dir)> {
        let top = st
            .lanes
            .iter()
            .filter(|l| l.side == side)
            .filter_map(|l| match (l.kind, signs) {
                (LaneKind::BarText(r), false) | (LaneKind::Signs(r), true) => Some(r),
                _ => None,
            })
            .max();
        let kind = |r: u8| {
            if signs {
                LaneKind::Signs(r)
            } else {
                LaneKind::BarText(r)
            }
        };
        top.map_or(Vec::new(), |top| {
            (0..=top).map(|r| (kind(r), side)).collect()
        })
    };
    let mut order = vec![
        (LaneKind::Dynamics, Dir::Down),
        (LaneKind::Dynamics, Dir::Up),
        (LaneKind::Texts, Dir::Down),
        (LaneKind::Texts, Dir::Up),
        (LaneKind::Pedal, Dir::Down),
    ];
    order.extend(ranks(false, Dir::Down));
    order.extend(ranks(false, Dir::Up));
    order.push((LaneKind::Tempo, Dir::Up));
    order.extend(ranks(true, Dir::Up));
    order.push((LaneKind::Marks, Dir::Up));
    let lanes = std::mem::take(&mut st.lanes);
    for s in 0..staves {
        for &(kind, side) in &order {
            if (kind, side) == (LaneKind::Texts, Dir::Up) {
                st.breaths_apart(s);
            }
            for lane in lanes.iter().filter(|l| l.staff == s && l.kind == kind && l.side == side) {
                st.place(lane);
            }
        }
    }
    st.out
}

impl<'v, 'a> Stage<'v, 'a> {
    fn new(view: &'v SystemView<'a>, outlines: Vec<Outline>) -> Self {
        let staves = outlines.len();
        Stage {
            view,
            font: view.ctx.font,
            out: Vec::new(),
            outlines,
            digits: vec![Outline::new(); staves],
            changes: vec![Outline::new(); staves],
            notes: HashMap::new(),
            stems: HashMap::new(),
            lanes: Vec::new(),
            chains: 0,
            boxes: HashMap::new(),
            spread: HashMap::new(),
            breaths: Vec::new(),
        }
    }

    fn bbox(&mut self, code: u32) -> Option<Rect> {
        let font = self.font;
        *self.boxes.entry(code).or_insert_with(|| font.bbox(code))
    }

    /// Middle of the dynamic letters above their baseline, where hairpins and the dashes of
    /// spelled-out crescendos run, so they read as one line with the letters: half the height
    /// of the font's `dynamicMezzo` (Emmentaler 0.60, Bravura 0.55).
    fn dyn_mid(&mut self) -> f32 {
        self.bbox(smufl::DYNAMIC_MEZZO).map_or(0.55, |b| (-b.y0 / 2.0).max(0.0))
    }

    fn staff_lines(&self, staff: usize) -> (f32, f32) {
        let lines = self.view.ctx.piece.staves.get(staff).map_or(5, |s| s.lines.max(1));
        let half = f32::from(lines - 1) / 2.0;
        (2.0 - half, 2.0 + half)
    }

    /// The outer staff line's outer edge on a side, outward coordinates.
    fn staff_edge(&self, staff: usize, side: Dir) -> f32 {
        let (top, bottom) = self.staff_lines(staff);
        let h = self.font.defaults().staff_line_thickness / 2.0;
        match side {
            Dir::Down => bottom + h,
            Dir::Up => -(top - h),
        }
    }

    /// The octave bracket encloses articulations; texts and dynamics then clear its ink.
    fn ottavas(&mut self) {
        self.out.extend(super::ottavas::draw(self.view, &mut self.outlines));
    }

    fn push(&mut self, staff: usize, shape: Shape, role: Role, element: Option<u32>, addr: Addr) {
        self.out.push(Item { shape, role, element, staff: Some(staff as u16), addr });
    }

    /// The address of mark `k` of event `(measure, measure voice, event)`.
    fn mark_addr(&self, measure: usize, voice: usize, event: usize, k: usize) -> Addr {
        self.view.ctx.event_addr(measure, voice, event, EventPart::Mark(k as u16))
    }

    fn new_chain(&mut self) -> usize {
        self.chains += 1;
        self.chains
    }

    fn lane(&mut self, staff: usize, side: Dir, kind: LaneKind) -> usize {
        if let Some(i) = self.lanes.iter().position(|l| l.staff == staff && l.side == side && l.kind == kind) {
            return i;
        }
        self.lanes.push(Lane { staff, side, kind, objs: Vec::new(), dynamics: Vec::new(), spans: Vec::new() });
        self.lanes.len() - 1
    }

    // ---- breath marks and caesuras

    /// Breath marks and caesuras ([`Mark::Breath`]): the sign's origin on the top line of its
    /// note's staff, whatever the voice and the stem (a caesura [`CAESURA_BELOW`] lower, so it
    /// cuts through that line); its right edge [`BREATH_NEXT`] before the ink of the column it
    /// stands before on that staff ([`breath_next`]), or [`BREATH_BAR`] before the body end when
    /// it ends its bar, also at the end of a line ([`breath_rods`] gives the room); raised over
    /// any ink drawn there before (a beam, a slur). The voices of one staff with a sign at one
    /// moment draw one, a caesura where any of them writes one, else the first voice's; its
    /// address is that mark's. Drawn before the scripts, its box in the staff's outline, so
    /// scripts, dynamics, texts and tempo marks clear it.
    fn breath_marks(&mut self) {
        let view = self.view;
        let ctx = view.ctx;
        for mp in view.measures {
            let k = mp.measure;
            let cols = ctx.columns(k);
            let list = breaths(ctx.piece, k);
            let mut chosen: Vec<Breath> = Vec::new();
            for b in list {
                match chosen.iter_mut().find(|c| c.staff == b.staff && c.at == b.at) {
                    Some(c) if c.kind == BreathKind::Comma && b.kind == BreathKind::Caesura => *c = b,
                    Some(_) => {}
                    None => chosen.push(b),
                }
            }
            for b in chosen {
                let Some(&ni) = self.notes.get(&(k, b.voice, b.event)) else { continue };
                let n = view.notes[ni];
                let code = breath_glyph(b.kind);
                let Some(bx) = self.bbox(code) else { continue };
                let right = match breath_next(cols, &b) {
                    Some(c) => mp.cols[c] + cols.columns[c].extents[n.staff].left - BREATH_NEXT,
                    None => mp.end - BREATH_BAR,
                };
                let x = right - bx.x1;
                let below = if b.kind == BreathKind::Caesura { CAESURA_BELOW } else { 0.0 };
                let mut y = self.staff_lines(n.staff).0 + below;
                y -= self.outlines[n.staff].clear_shift(bx.translate(x, y), Dir::Up, SCRIPT_PAD, SCRIPT_HPAD);
                let addr = self.mark_addr(k, b.voice, b.event, b.mark);
                self.push(n.staff, Shape::Glyph { code, x, y, scale: 1.0 }, Role::Articulation, n.element, addr);
                self.outlines[n.staff].add(bx.translate(x, y));
                self.breaths.push((n.staff, bx.translate(x, y)));
            }
        }
    }

    /// Before the words above staff `staff` (texts, tempo marks, rehearsal marks and section
    /// labels) are placed: each breath mark or caesura on it widened by [`BREATH_WORD_GAP`] to
    /// either side in the outline, so a word that would come nearer to it stands above it, never
    /// beside it at its height, where the comma reads as punctuation ("Andante ,", "♩ = 80, Più
    /// mosso").
    fn breaths_apart(&mut self, staff: usize) {
        for &(s, r) in &self.breaths {
            if s == staff {
                self.outlines[s].add(Rect::new(r.x0 - BREATH_WORD_GAP, r.y0, r.x1 + BREATH_WORD_GAP, r.y1));
            }
        }
    }

    fn trills(&mut self) {
        self.out.extend(super::trills::draw(self.view, &mut self.outlines));
    }

    // ---- scripts

    /// The scripts of every note and rest, each side of a note one stack. Where the voices of
    /// one moment on a staff have fingerings on the same side, those fingerings and the scripts
    /// beyond them form one stack by pitch ([`finger_key`]) from the outermost of the notes'
    /// nearer scripts, so the top number belongs to the top note there too.
    fn scripts(&mut self) {
        let view = self.view;
        let lists: Vec<Vec<NoteScript>> = view.notes.iter().map(|n| self.note_scripts(n)).collect();
        let moment = |i: usize, side: Dir| {
            let n = &view.notes[i];
            (n.staff, n.measure, n.x.to_bits(), side == Dir::Up)
        };
        let mut moments: HashMap<(usize, usize, u32, bool), Vec<usize>> = HashMap::new();
        for (i, list) in lists.iter().enumerate() {
            for side in [Dir::Up, Dir::Down] {
                if list.iter().any(|s| s.side == side && matches!(s.glyphs, Glyphs::Fingers(_))) {
                    moments.entry(moment(i, side)).or_default().push(i);
                }
            }
        }
        let mut done: HashSet<(usize, bool)> = HashSet::new();
        for i in 0..lists.len() {
            for side in [Dir::Up, Dir::Down] {
                if !done.insert((i, side == Dir::Up)) {
                    continue;
                }
                match moments.get(&moment(i, side)).filter(|g| g.len() > 1 && g.contains(&i)) {
                    Some(group) => {
                        done.extend(group.iter().map(|&j| (j, side == Dir::Up)));
                        self.stack_moment(group, side, &lists);
                    }
                    None => self.stack_moment(&[i], side, &lists),
                }
            }
        }
    }

    /// The scripts of a note, sorted by rank, order and mark.
    fn note_scripts(&self, n: &PlacedNote) -> Vec<NoteScript<'a>> {
        let piece = self.view.ctx.piece;
        let ev = self.view.event(n);
        let mut list: Vec<NoteScript> = Vec::new();
        for (i, m) in ev.marks.iter().enumerate() {
            match m {
                Mark::Articulation { name, side } => {
                    if name == "trill" && ev.marks.iter().any(|m| matches!(m, Mark::TrillStart { .. })) { continue; }
                    let Some(d) = script_def(name) else { continue };
                    let s = script_side(n.note, d.home, *side);
                    list.push(NoteScript { rank: d.rank, order: finger_key(n, None, s), mark: i, glyphs: Glyphs::One(d.above, d.below), fit: d.fit, side: s });
                }
                Mark::Fingering { fingers, side, head } => {
                    let s = fingering_dir(piece, n.note, *side);
                    list.push(NoteScript { rank: RANK_FINGERING, order: finger_key(n, *head, s), mark: i, glyphs: Glyphs::Fingers(fingers), fit: Fit::Outside, side: s });
                }
                _ => {}
            }
        }
        list.sort_by_key(|s| (s.rank, s.order, s.mark));
        list
    }

    /// Stacks the scripts on `side` of the notes `group`: one note, or the voices of one moment
    /// whose fingerings stand on that side ([`Stage::scripts`]). There the scripts nearer than
    /// the fingerings stay on their own notes; the rest stack together.
    fn stack_moment(&mut self, group: &[usize], side: Dir, lists: &[Vec<NoteScript>]) {
        let view = self.view;
        let joint = group.len() > 1;
        let mut near = f32::NEG_INFINITY;
        let mut staff = 0;
        // (rank, order, note in the group, mark) and the script.
        let mut beyond: Vec<(ScriptKey, Script)> = Vec::new();
        for (gi, &i) in group.iter().enumerate() {
            let n = view.notes[i];
            let mine: Vec<&NoteScript> = lists[i].iter().filter(|s| s.side == side).collect();
            if mine.is_empty() {
                continue;
            }
            staff = n.staff;
            let (cx, anchor) = self.anchor(&n, side);
            let at = At { cx, element: n.element, scale: n.note.scale };
            let mut scripts: Vec<Script> = mine.iter().map(|s| self.script(&n, s, side, at)).collect();
            self.centre_changes(&n, side, &mut scripts);
            let split = if joint { mine.iter().position(|s| s.rank >= RANK_FINGERING).unwrap_or(mine.len()) } else { mine.len() };
            let outer = scripts.split_off(split);
            near = near.max(self.stack_from(n.staff, anchor + SCRIPT_PAD, side, &scripts));
            beyond.extend(mine[split..].iter().zip(outer).map(|(s, script)| ((s.rank, s.order, gi, s.mark), script)));
        }
        if beyond.is_empty() {
            return;
        }
        beyond.sort_by_key(|b| b.0);
        let list: Vec<Script> = beyond.into_iter().map(|b| b.1).collect();
        self.stack_from(staff, near, side, &list);
    }

    /// A note's script to stack, at `at` (a fingering at the note's scale).
    fn script(&mut self, n: &PlacedNote, s: &NoteScript, side: Dir, at: At) -> Script {
        let addr = self.mark_addr(n.measure, n.voice, n.event, s.mark);
        match s.glyphs {
            Glyphs::One(above, below) => Script::glyph(if side == Dir::Up { above } else { below }, s.fit, addr, at),
            Glyphs::Fingers(fingers) => {
                let parts = finger_parts(|c| self.bbox(c), fingers, n.note.scale);
                Script { parts, fit: s.fit, addr, fingering: true, at }
            }
        }
    }

    /// The box of a script's glyphs at their scale, around its first origin.
    fn parts_box(&mut self, parts: &[(u32, f32)], scale: f32) -> Option<Rect> {
        parts_box(|c| self.bbox(c), parts, scale)
    }

    /// Sets the column of the fingerings of a note's side when a finger change is among them:
    /// the head column, a digit stacked with the change included.
    fn centre_changes(&mut self, n: &PlacedNote, side: Dir, list: &mut [Script]) {
        let scale = n.note.scale;
        let mut width = None;
        for s in list.iter().filter(|s| s.is_change()) {
            if let Some(b) = self.parts_box(&s.parts, scale) {
                width = Some(width.unwrap_or(0.0f32).max(b.x1 - b.x0));
            }
        }
        let Some(width) = width else { return };
        let cx = self.head_column(n, side);
        let cx = self.clear_of_bars(n, side, cx, width);
        for s in list.iter_mut().filter(|s| s.fingering) {
            s.at.cx = cx;
        }
    }

    /// Centre x of a script `width` wide at `cx`, moved along the bar to keep
    /// [`FINGER_BAR_PAD`] from the bar lines on `side` of the note's staff where they stand
    /// there: where the system shows the next staff on that side and it belongs to the same
    /// brace or bracket, as the system draws bar lines between staves. Where the bar is
    /// narrower than that (the spacing gives it the room, [`change_rods`]), centred between
    /// its bar lines.
    fn clear_of_bars(&self, n: &PlacedNote, side: Dir, cx: f32, width: f32) -> f32 {
        let view = self.view;
        let ctx = view.ctx;
        // The system's number counts only as the first or not, and the first starts the piece.
        let shown = ctx.visibility.shown(view.first, view.last, usize::from(view.first > 0));
        let Some(i) = shown.iter().position(|&s| s == n.staff) else { return cx };
        let next = match side {
            Dir::Up => i.checked_sub(1).map(|j| shown[j]),
            Dir::Down => shown.get(i + 1).copied(),
        };
        let Some(other) = next else { return cx };
        let (a, b) = (n.staff.min(other), n.staff.max(other));
        let joined = ctx.piece.groups.iter().any(|g| matches!(g.kind, GroupKind::Brace | GroupKind::Bracket) && g.first <= a && b <= g.last);
        if !joined {
            return cx;
        }
        let room = width / 2.0 + FINGER_BAR_PAD;
        let left = n.measure.checked_sub(1).and_then(|k| view.measure(k)).map(|before| before.bar_x + bar_width(ctx.bar_after(before.measure, view.last), self.font));
        let right = view.measure(n.measure).map(|mp| mp.bar_x);
        if let (Some(l), Some(r)) = (left, right) {
            if r - l < 2.0 * room {
                return (l + r) / 2.0;
            }
        }
        let cx = left.map_or(cx, |l| cx.max(l + room));
        right.map_or(cx, |r| cx.min(r - room))
    }

    /// How far a fingering at `r` must step outward from its neighbours on the staff: a change
    /// keeps [`FINGER_CHANGE_HPAD`] from every fingering, a digit from the changes.
    fn finger_shift(&self, staff: usize, r: Rect, side: Dir, change: bool) -> f32 {
        let from_changes = self.changes[staff].clear_shift(r, side, SCRIPT_PAD, FINGER_CHANGE_HPAD);
        if change {
            from_changes.max(self.digits[staff].clear_shift(r, side, SCRIPT_PAD, FINGER_CHANGE_HPAD))
        } else {
            from_changes
        }
    }

    /// x of the centre of the note's main heads (or its rest).
    fn head_column(&mut self, n: &PlacedNote, side: Dir) -> f32 {
        let note = n.note;
        if note.heads.is_empty() {
            return self.anchor(n, side).0;
        }
        let main: Vec<_> = note.heads.iter().filter(|h| !h.displaced).collect();
        let main = if main.is_empty() { note.heads.iter().collect() } else { main };
        let l = main.iter().map(|h| h.x).fold(f32::INFINITY, f32::min);
        let r = main.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max);
        n.x + (l + r) / 2.0
    }

    /// Centre x and the outward coordinate of the note's outermost ink on a side: its
    /// outermost head (or rest), or its stem end when the stem points to that side.
    fn anchor(&mut self, n: &PlacedNote, side: Dir) -> (f32, f32) {
        let note = n.note;
        if note.heads.is_empty() {
            if let Some(r) = note.rest {
                let b = self.bbox(r.glyph).unwrap_or_default();
                let b = Rect::new(b.x0 * note.scale, b.y0 * note.scale, b.x1 * note.scale, b.y1 * note.scale)
                    .translate(n.x + r.x, super::staff_y(r.pos as f32));
                return ((b.x0 + b.x1) / 2.0, out_range(&b, side).1);
            }
            return (n.x, 0.0);
        }
        if let Some(s) = note.stem.filter(|s| s.dir == side) {
            let key = n.element.map(|e| if side == Dir::Up { e } else { e | DOWN_END });
            let (x, tip) = key.and_then(|k| self.stems.get(&k).copied()).unwrap_or((n.x + s.x, s.tip_y));
            return (x, y_of(tip, side));
        }
        let o = note.head_boxes().map(|b| out_range(&b, side).1).fold(f32::NEG_INFINITY, f32::max);
        (self.head_column(n, side), o)
    }

    /// How far a mark at `r` steps aside from ink beside it that would push it outward by more
    /// than [`ASIDE_PUSH`]: the least step that takes away most of the push, else none.
    fn step_aside(&self, staff: usize, r: Rect, side: Dir) -> f32 {
        let push = |dx: f32| self.outlines[staff].clear_shift(r.translate(dx, 0.0), side, SCRIPT_PAD, SCRIPT_HPAD);
        let here = push(0.0);
        if here <= ASIDE_PUSH {
            return 0.0;
        }
        let steps = (ASIDE_MAX / ASIDE_STEP).round() as i32;
        (1..=steps).flat_map(|k| [-k, k]).map(|k| k as f32 * ASIDE_STEP).find(|&dx| push(dx) < here - ASIDE_PUSH).unwrap_or(0.0)
    }

    /// Stacks scripts outward from `anchor` (outward coordinate) ([`Stage::stack_from`]).
    fn stack(&mut self, staff: usize, anchor: f32, side: Dir, list: &[Script]) {
        self.stack_from(staff, anchor + SCRIPT_PAD, side, list);
    }

    /// Stacks scripts outward from `near` (outward coordinate), each at the nearest free place:
    /// clear of all ink, in a space when it stands inside the staff, outside the lines when it
    /// may not stand there. The box of all a script's glyphs is what is placed. Returns where
    /// the next script would start.
    fn stack_from(&mut self, staff: usize, mut near: f32, side: Dir, list: &[Script]) -> f32 {
        let (top, bottom) = self.staff_lines(staff);
        let h = self.font.defaults().staff_line_thickness / 2.0;
        let band = out_range(&Rect::new(0.0, top - h, 1.0, bottom + h), side);
        for script in list {
            let (fit, addr, At { cx, element, scale }) = (script.fit, script.addr, script.at);
            let Some(b) = self.parts_box(&script.parts, scale) else { continue };
            let gx = cx - (b.x0 + b.x1) / 2.0;
            let (bn, _) = out_range(&b, side);
            let mut o = near - bn;
            // Beside what stands where the mark comes to rest: past the staff for one that may
            // not stand in it.
            let gx = if script.fingering {
                gx
            } else {
                let (rn, rf) = out_range(&b.translate(gx, y_of(o, side)), side);
                let inside = script.fit == Fit::Outside && rn < band.1 + SCRIPT_STAFF_PAD && rf > band.0 - SCRIPT_STAFF_PAD;
                let past = if inside { band.1 + SCRIPT_STAFF_PAD - rn } else { 0.0 };
                gx + self.step_aside(staff, b.translate(gx, y_of(o + past, side)), side)
            };
            for _ in 0..8 {
                let r = b.translate(gx, y_of(o, side));
                let mut moved = self.outlines[staff].clear_shift(r, side, SCRIPT_PAD, SCRIPT_HPAD);
                o += moved;
                if script.fingering {
                    let d = self.finger_shift(staff, b.translate(gx, y_of(o, side)), side, script.is_change());
                    o += d;
                    moved += d;
                }
                let r = b.translate(gx, y_of(o, side));
                let (rn, rf) = out_range(&r, side);
                match fit {
                    Fit::Outside => {
                        if rn < band.1 + SCRIPT_STAFF_PAD && rf > band.0 - SCRIPT_STAFF_PAD {
                            let d = band.1 + SCRIPT_STAFF_PAD - rn;
                            o += d;
                            moved += d;
                        }
                    }
                    Fit::Space => {
                        let yc = (r.y0 + r.y1) / 2.0;
                        let d = (snap_to_space(yc, top, bottom, side) - yc).abs();
                        o += d;
                        moved += d;
                    }
                }
                if moved < 1e-4 {
                    break;
                }
            }
            let y = y_of(o, side);
            let placed = b.translate(gx, y);
            for &(code, dx) in &script.parts {
                self.push(staff, Shape::Glyph { code, x: gx + dx, y, scale }, Role::Articulation, element, addr);
            }
            self.outlines[staff].add(placed);
            if script.is_change() {
                self.changes[staff].add(placed);
            } else if script.fingering {
                self.digits[staff].add(placed);
            }
            near = out_range(&placed, side).1 + SCRIPT_GAP;
        }
        near
    }

    /// Fermatas (and other scripts) on whole-bar rests, centred over the rest.
    fn measure_rest_scripts(&mut self) {
        let view = self.view;
        let ctx = view.ctx;
        for mp in view.measures {
            let k = mp.measure;
            for r in &ctx.cols[k].measure_rests {
                let ev = &ctx.piece.measures[k].voices[r.voice].events[r.event];
                let mut list: Vec<(u8, usize, u32, u32, Dir)> = Vec::new();
                // In a staff with several voices the rest's own voice side, as on any other
                // note or rest ([`script_side`]): voice 2's fermata below [lit; LilyPond puts it
                // above].
                let vdir = ctx.notated.measures.get(k).and_then(|m| m.voices.get(r.voice)).and_then(|v| v.events.get(r.event)).and_then(|e| e.voice_dir);
                for (i, m) in ev.marks.iter().enumerate() {
                    if let Mark::Articulation { name, side } = m {
                        let Some(d) = script_def(name) else { continue };
                        let s = match side {
                            Side::Above => Dir::Up,
                            Side::Below => Dir::Down,
                            Side::Auto => vdir.unwrap_or(Dir::Up),
                        };
                        list.push((d.rank, i, d.above, d.below, s));
                    }
                }
                if list.is_empty() {
                    continue;
                }
                list.sort_by_key(|s| (s.0, s.1));
                let x = (mp.start + mp.end) / 2.0 - r.width / 2.0;
                let b = self.bbox(r.glyph).unwrap_or_default().translate(x, super::staff_y(r.pos as f32));
                let at = At { cx: (b.x0 + b.x1) / 2.0, element: self.element(k, r.voice, r.event), scale: 1.0 };
                for side in [Dir::Up, Dir::Down] {
                    let mine: Vec<Script> = list
                        .iter()
                        .filter(|s| s.4 == side)
                        .map(|s| Script::glyph(if side == Dir::Up { s.2 } else { s.3 }, Fit::Outside, self.mark_addr(k, r.voice, r.event, s.1), at))
                        .collect();
                    if !mine.is_empty() {
                        self.stack(r.staff, out_range(&b, side).1, side, &mine);
                    }
                }
            }
        }
    }

    // ---- events and x positions

    fn element(&self, k: usize, vi: usize, ei: usize) -> Option<u32> {
        self.view.ctx.elements.get(k).and_then(|m| m.get(vi)).and_then(|v| v.get(ei)).copied().flatten()
    }

    /// The address of a part of measure `k`.
    fn measure_addr(&self, k: usize, part: MeasurePart) -> Addr {
        Addr::of(self.view.ctx.measure_target(k, part))
    }

    /// x of a moment in a measure: its rhythmic column, else between the neighbouring columns
    /// in proportion to time.
    fn x_at(&self, k: usize, onset: Frac) -> f32 {
        let view = self.view;
        let Some(mp) = view.measure(k) else { return view.line_start };
        let cols = &view.ctx.cols[k].columns;
        if let Some(ci) = cols.iter().position(|c| c.grace == 0 && c.onset == onset) {
            return mp.cols[ci];
        }
        let t = frac_f64(onset);
        let mut prev = (0.0f64, mp.start);
        let mut next = (view.ctx.cols[k].length, mp.end);
        for (ci, c) in cols.iter().enumerate() {
            if c.grace != 0 {
                continue;
            }
            if c.time <= t {
                prev = (c.time, mp.cols[ci]);
            } else {
                next = (c.time, mp.cols[ci]);
                break;
            }
        }
        if next.0 <= prev.0 {
            return prev.1;
        }
        prev.1 + (next.1 - prev.1) * ((t - prev.0) / (next.0 - prev.0)) as f32
    }

    fn geom(&mut self, k: usize, vi: usize, ei: usize) -> Geom {
        if let Some(&ni) = self.notes.get(&(k, vi, ei)) {
            let n = self.view.notes[ni];
            let note = n.note;
            if !note.heads.is_empty() {
                let l = note.heads.iter().map(|h| h.x).fold(f32::INFINITY, f32::min);
                let r = note.heads.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max);
                let main: Vec<_> = note.heads.iter().filter(|h| !h.displaced).collect();
                let (ml, mr) = if main.is_empty() {
                    (l, r)
                } else {
                    (
                        main.iter().map(|h| h.x).fold(f32::INFINITY, f32::min),
                        main.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max),
                    )
                };
                return Geom { cx: n.x + (ml + mr) / 2.0, left: n.x + l, right: n.x + r, element: n.element };
            }
            if let Some(rest) = note.rest {
                let b = self.bbox(rest.glyph).unwrap_or_default();
                let x = n.x + rest.x;
                return Geom { cx: x + (b.x0 + b.x1) / 2.0, left: x + b.x0, right: x + b.x1, element: n.element };
            }
        }
        let ev = &self.view.ctx.piece.measures[k].voices[vi].events[ei];
        let element = self.element(k, vi, ei);
        if matches!(ev.kind, EventKind::MeasureRest) {
            if let Some(mp) = self.view.measure(k) {
                let x = (mp.start + mp.end) / 2.0;
                return Geom { cx: x, left: x - 0.75, right: x + 0.75, element };
            }
        }
        let x = self.spread.get(&(k, vi, ei)).copied().unwrap_or_else(|| self.x_at(k, ev.onset));
        spacer_geom(x, element)
    }

    /// Spacers between columns that start or end hairpins, moved apart where those hairpins
    /// would be shorter than their least length. Such a spacer has no column: its x is its
    /// time's share of the room between the columns around it (a swell on short spacers under
    /// a held note), and [`spacer_rods`] makes that room as long as the hairpins need. Per
    /// measure, stream and branch, in time order, a spacer moves right as far as the hairpin
    /// ending at it needs (the gap at a swell's joint, or before the dynamic it ends on,
    /// included), then left where the room after it runs out (the next column, or the bar line
    /// or line end a hairpin stops at). So the hairpins keep their least length and their row
    /// inside their bar; a spacer that starts a hairpin also stays [`HAIRPIN_GAP`] after the
    /// dynamic before it ([`prior_dynamic`]). A spacer stays between the columns around it, a
    /// dynamic on it clear of their notes; one whose hairpins have their length stays where it
    /// is, but a hairpin ending at the box of a bar's last spacer (`\!`) stops before the bar
    /// line.
    fn spread_spacers(&mut self) -> HashMap<(usize, usize, usize), f32> {
        /// A spacer that starts or ends a hairpin.
        struct Node {
            at: (usize, usize, usize),
            /// Measure, measure voice and branch: the spacers placed together.
            group: (usize, usize, u8),
            onset: Frac,
            /// Its x in proportion to time, and the least and greatest x it may take.
            q: f32,
            lo: f32,
            hi: f32,
            /// Where a hairpin starting at it starts, and where one ending at it ends, from x.
            starts: f32,
            ends: f32,
        }
        let view = self.view;
        let piece = view.ctx.piece;
        let font = self.font;
        let event = |(k, vi, ei): (usize, usize, usize)| piece.measures.get(k)?.voices.get(vi)?.events.get(ei);
        let floating = |at: (usize, usize, usize)| {
            (view.first..=view.last).contains(&at.0)
                && event(at).is_some_and(|e| {
                    e.kind == EventKind::Spacer && e.grace.is_none() && !view.ctx.cols[at.0].columns.iter().any(|c| c.grace == 0 && c.onset == e.onset)
                })
        };
        // As [`Stage::dynamics_and_texts`] draws them: a hairpin starts after the dynamics of its
        // event, else at its left edge; one ends before the dynamics of its event, at its right
        // edge for a `\!` alone, else before the event.
        let starts_at = |e: &Event, g: Geom| dynamics_ink(e, g.cx, font).map_or(g.left, |(_, r)| r + HAIRPIN_GAP);
        let ends_at = |e: &Event, g: Geom| match dynamics_ink(e, g.cx, font) {
            Some((l, _)) => l - HAIRPIN_GAP,
            None if e.marks.contains(&Mark::HairpinEnd) && !e.marks.iter().any(|m| span_of(m).is_some()) => g.right,
            None => g.left - HAIRPIN_GAP,
        };
        let make = |st: &Self, at: (usize, usize, usize)| -> Option<Node> {
            let e = event(at)?;
            let m = view.measure(at.0)?;
            let q = st.x_at(at.0, e.onset);
            let t = frac_f64(e.onset);
            // The columns around it: (x, whether the next is the body's end).
            let (mut prev, mut next) = (m.start, (m.end, true));
            for (ci, c) in view.ctx.cols[at.0].columns.iter().enumerate().filter(|(_, c)| c.grace == 0) {
                if c.time < t {
                    prev = m.cols[ci];
                } else {
                    next = (m.cols[ci], false);
                    break;
                }
            }
            let g = spacer_geom(0.0, None);
            let ends = ends_at(e, g);
            // Its box, or its dynamics, stays between the notes around it, so a dynamic never
            // reads as theirs.
            let (lo, hi) = match dynamics_ink(e, g.cx, font) {
                Some((l, r)) => (prev + g.right - l, next.0 - r),
                None => (prev, next.0 - g.right),
            };
            let mut hi = q.max(hi);
            if ends > 0.0 && next.1 {
                // A hairpin ending at the box of the bar's last spacer stops before the bar line.
                hi = hi.min(m.bar_x - HAIRPIN_GAP - ends);
            }
            Some(Node { at, group: (at.0, at.1, e.sub), onset: e.onset, q, lo: lo.min(q), hi, starts: starts_at(e, g), ends })
        };
        let spanners: Vec<Spanner> = view.ctx.spanners.iter().filter(|sp| matches!(sp.span, Span::Hairpin { .. })).copied().collect();
        let mut nodes: Vec<Node> = Vec::new();
        for sp in &spanners {
            for at in [Some((sp.start.0, sp.start.1, sp.start.2)), sp.end].into_iter().flatten() {
                if floating(at) && !nodes.iter().any(|n| n.at == at) {
                    nodes.extend(make(self, at));
                }
            }
        }
        if nodes.is_empty() {
            return HashMap::new();
        }
        // Links (from, to, least distance between their x): hairpins between two spacers of one
        // group (start, end), the others bound their spacer; and the gap after the dynamic
        // before a start spacer ([`prior_dynamic`]): a spacer of its group with that dynamic
        // becomes a node linked to it, a dynamic at a column bounds it.
        let mut links: Vec<(usize, usize, f32)> = Vec::new();
        for a in 0..nodes.len() {
            let at = nodes[a].at;
            if !spanners.iter().any(|sp| (sp.start.0, sp.start.1, sp.start.2) == at) {
                continue;
            }
            let Some(di) = prior_dynamic(piece, at.0, at.1, at.2) else { continue };
            let d = (at.0, at.1, di);
            let Some(e) = event(d) else { continue };
            if !floating(d) {
                let g = self.dyn_geom(d.0, d.1, d.2);
                if let Some((_, r)) = dynamics_ink(e, g.cx, font) {
                    nodes[a].lo = nodes[a].lo.max(r + HAIRPIN_GAP - nodes[a].starts);
                }
            } else if e.sub == nodes[a].group.2 {
                let i = match nodes.iter().position(|n| n.at == d) {
                    Some(i) => i,
                    None => {
                        let Some(n) = make(self, d) else { continue };
                        nodes.push(n);
                        nodes.len() - 1
                    }
                };
                let r = dynamics_ink(e, spacer_geom(0.0, None).cx, font).map_or(0.0, |x| x.1);
                links.push((i, a, r + HAIRPIN_GAP - nodes[a].starts));
            }
        }
        let last = view.measure(view.last).map_or(view.width, |m| m.bar_x);
        for sp in &spanners {
            let s = (sp.start.0, sp.start.1, sp.start.2);
            let a = nodes.iter().position(|n| n.at == s);
            let b = sp.end.and_then(|t| nodes.iter().position(|n| n.at == t));
            match (a, b) {
                (None, None) => continue,
                (Some(a), Some(b)) if nodes[a].group == nodes[b].group => {
                    links.push((a, b, HAIRPIN_MIN_LEN + nodes[a].starts - nodes[b].ends));
                    continue;
                }
                _ => {}
            }
            if let Some(b) = b {
                // From a column (after the dynamic before it there), another group's spacer, or
                // the line's start (carried into it).
                let from = match (a, event(s)) {
                    (Some(a), Some(e)) => Some(starts_at(e, spacer_geom(nodes[a].q, None))),
                    (None, _) if s.0 < view.first => Some(view.line_start),
                    (None, Some(e)) => {
                        let x = starts_at(e, self.dyn_geom(s.0, s.1, s.2));
                        let prior = prior_dynamic(piece, s.0, s.1, s.2).map(|di| (s.0, s.1, di)).filter(|&d| !floating(d));
                        let after = prior.and_then(|d| {
                            let g = self.dyn_geom(d.0, d.1, d.2);
                            event(d).and_then(|e| dynamics_ink(e, g.cx, font)).map(|(_, r)| r + HAIRPIN_GAP)
                        });
                        Some(after.map_or(x, |a| x.max(a)))
                    }
                    _ => None,
                };
                if let Some(x) = from {
                    nodes[b].lo = nodes[b].lo.max(x + HAIRPIN_MIN_LEN - nodes[b].ends);
                }
            }
            if let Some(a) = a {
                // To a column, another group's spacer, the bar line or the line's end; none for a
                // hairpin broken there.
                let to = match sp.end {
                    None => view.measure(s.0).map(|m| m.bar_x - HAIRPIN_GAP),
                    Some(t) if t.0 > view.last => {
                        (t.0 == view.last + 1 && event(t).is_some_and(|e| e.onset.is_zero())).then_some(last - HAIRPIN_GAP)
                    }
                    Some(t) => event(t).map(|e| {
                        let g = match b {
                            Some(b) => spacer_geom(nodes[b].q, None),
                            None => self.dyn_geom(t.0, t.1, t.2),
                        };
                        let x = ends_at(e, g);
                        match self.bar_before(t.0) {
                            Some(bx) if e.onset.is_zero() && t.0 > s.0 => x.min(bx - HAIRPIN_GAP),
                            _ => x,
                        }
                    }),
                };
                if let Some(x) = to {
                    nodes[a].hi = nodes[a].hi.min(x - HAIRPIN_MIN_LEN - nodes[a].starts);
                }
            }
        }
        // Per group in time order: pushed right by what each needs after the one before, then
        // pulled left by the room after it. Where the room is still too short (a hairpin from a
        // bar before, which no rod of this bar sees), each keeps its own room and the hairpins
        // are drawn as without the move (at their least length, the next one after it, the
        // dynamic at its end on a row of its own).
        let mut groups: HashMap<(usize, usize, u8), Vec<usize>> = HashMap::new();
        for (i, n) in nodes.iter().enumerate() {
            groups.entry(n.group).or_default().push(i);
        }
        let need = |a: usize, b: usize| links.iter().filter(|l| (l.0, l.1) == (a, b)).map(|l| l.2).fold(0.0, f32::max);
        let mut out = HashMap::new();
        for list in groups.values_mut() {
            list.sort_by_key(|&i| nodes[i].onset);
            let mut x: Vec<f32> = list.iter().map(|&i| nodes[i].q.max(nodes[i].lo)).collect();
            for j in 1..list.len() {
                x[j] = x[j].max(x[j - 1] + need(list[j - 1], list[j]));
            }
            for j in (0..list.len()).rev() {
                x[j] = x[j].min(nodes[list[j]].hi);
                if j + 1 < list.len() {
                    x[j] = x[j].min(x[j + 1] - need(list[j], list[j + 1]));
                }
            }
            for j in 0..list.len() {
                x[j] = x[j].max(nodes[list[j]].lo);
            }
            for (j, &i) in list.iter().enumerate() {
                if (x[j] - nodes[i].q).abs() > 1e-4 {
                    out.insert(nodes[i].at, x[j]);
                }
            }
        }
        out
    }

    /// x of the right edge of the bar line before measure `k`; `None` at the line start.
    fn bar_right_before(&self, k: usize) -> Option<f32> {
        if k == self.view.first || k == 0 {
            return None;
        }
        let view = self.view;
        let mp = view.measure(k - 1)?;
        Some(mp.bar_x + bar_width(view.ctx.bar_after(k - 1, view.last), self.font))
    }

    /// x of the middle of the bar line before measure `k`; `None` at the line start.
    fn bar_before(&self, k: usize) -> Option<f32> {
        if k == self.view.first || k == 0 {
            return None;
        }
        let mp = self.view.measure(k - 1)?;
        Some(mp.bar_x + self.view.ctx.spacing[k - 1].bar_width / 2.0)
    }

    // ---- dynamics, hairpins, texts

    /// A dynamic centred on `cx` by its optical centre, baseline at y 0; with its left and
    /// right ink and the boxes of its letters ([`Obj::boxes`]).
    fn dynamic_shapes(&mut self, s: &str, cx: f32, element: Option<u32>, addr: Addr) -> (Shapes, f32, f32, Vec<Rect>) {
        let font = self.font;
        if let Some(code) = dynamic_glyph(s) {
            let b = self.bbox(code).unwrap_or_default();
            let oc = font.anchor(code, Anchor::OpticalCenter).map_or((b.x0 + b.x1) / 2.0, |p| p.0);
            let x = cx - oc;
            let boxes = self.letter_boxes(s, code).into_iter().map(|r| r.translate(x, 0.0)).collect();
            return (vec![(Shape::Glyph { code, x, y: 0.0, scale: 1.0 }, Role::Dynamic, element, addr)], x + b.x0, x + b.x1, boxes);
        }
        // Letter by letter, centred by their advance as a glyph is by its optical centre.
        let (letters, width) = dynamic_letters(font, s);
        let x0 = cx - width / 2.0;
        let shapes = letters.into_iter().map(|(c, x)| (Shape::Glyph { code: c, x: x0 + x, y: 0.0, scale: 1.0 }, Role::Dynamic, element, addr)).collect();
        (shapes, x0, x0 + width, Vec::new())
    }

    /// [`dynamic_letter_boxes`].
    fn letter_boxes(&mut self, s: &str, code: u32) -> Vec<Rect> {
        dynamic_letter_boxes(self.font, s, code)
    }

    /// Geometry of an event for its dynamics and spanners: a whole-bar rest's belong to its
    /// measure's first moment, where they take effect: centred on what stands in that column on the
    /// staff (a head, else a rest; else a black head's width from the column), not the centred
    /// rest. Every other event: [`Stage::geom`].
    fn dyn_geom(&mut self, k: usize, vi: usize, ei: usize) -> Geom {
        let piece = self.view.ctx.piece;
        let ev = &piece.measures[k].voices[vi].events[ei];
        if !matches!(ev.kind, EventKind::MeasureRest) {
            return self.geom(k, vi, ei);
        }
        let element = self.element(k, vi, ei);
        let staff = piece.voices.get(piece.measures[k].voices[vi].voice).map_or(0, |v| v.staff);
        let view = self.view;
        let at: Vec<(usize, usize, bool)> = view
            .notes
            .iter()
            .filter(|n| n.measure == k && n.staff == staff && view.event(n).onset == ev.onset && view.event(n).grace.is_none())
            .map(|n| (n.voice, n.event, !n.note.heads.is_empty()))
            .collect();
        if let Some(&(v, e, _)) = at.iter().find(|a| a.2).or(at.first()) {
            return Geom { element, ..self.geom(k, v, e) };
        }
        let x = self.x_at(k, ev.onset);
        let w = self.bbox(smufl::NOTEHEAD_BLACK).map_or(1.18, |b| b.x1 - b.x0);
        Geom { cx: x + w / 2.0, left: x, right: x + w, element }
    }

    /// Dynamics, hairpins, spelled-out crescendos and texts of one voice in this system.
    fn dynamics_and_texts(&mut self, pv: usize) {
        let view = self.view;
        let piece = view.ctx.piece;
        let staff = piece.voices[pv].staff.min(piece.staves.len().saturating_sub(1));
        let combined = piece.staves.iter().any(|s| s.merged_into == Some(staff));
        // This voice's spanners as [`spanners`] pairs them: those carried into the line (ended on
        // it or later: one that nothing ends stops at its own bar line) and those starting on it.
        let mut open: Vec<Open> = Vec::new();
        let mut starting: HashMap<(usize, usize, usize), Spanner> = HashMap::new();
        for sp in view.ctx.spanners.iter().filter(|sp| sp.voice == pv) {
            let (k, vi, ei, mi) = sp.start;
            if k >= view.first {
                if k <= view.last {
                    starting.insert((k, vi, ei), *sp);
                }
                continue;
            }
            if sp.end.is_none_or(|e| e.0 < view.first) {
                continue;
            }
            let chain = self.new_chain();
            let lane = self.lane(staff, dynamics_side(piece, pv, view.first), LaneKind::Dynamics);
            // The piece after a line break belongs to the note and mark that started the
            // spanner.
            let element = self.element(k, vi, ei);
            let addr = self.mark_addr(k, vi, ei, mi);
            let at = (k, piece.measures[k].voices[vi].events[ei].onset);
            let x = view.line_start;
            open.push(Open { span: sp.span, lane, x, chain, element, addr, measure: view.first, at, continued: true, end: sp.end, bare: x, texts: Vec::new() });
        }
        for k in view.first..=view.last {
            let Some(vi) = bar_of(piece, k, pv) else { continue };
            let dside = dynamics_side(piece, pv, k);
            let events = &piece.measures[k].voices[vi].events;
            // A hairpin on a spacer at the moment of the dynamic before it in its stream (another
            // `<< \\ >>` branch's) starts after that dynamic, on its chain: the spacer comes after
            // the other events of its moment, so that dynamic is drawn first whichever branch
            // the source writes first ([`prior_dynamic`]).
            let waits = |ei: usize| {
                starting.get(&(k, vi, ei)).is_some_and(|sp| matches!(sp.span, Span::Hairpin { .. }))
                    && prior_dynamic(piece, k, vi, ei).is_some_and(|d| events[d].onset == events[ei].onset)
            };
            let mut order = time_order(events);
            order.sort_by_key(|&ei| (events[ei].onset, waits(ei)));
            for ei in order {
                let e = &events[ei];
                let relevant = |m: &Mark| span_of(m).is_some() || matches!(m, Mark::Dynamic(_) | Mark::HairpinEnd | Mark::Text { .. });
                if !e.marks.iter().any(relevant) {
                    continue;
                }
                // Texts keep the event's own place; dynamics and spanners take [`Stage::dyn_geom`].
                let g = self.geom(k, vi, ei);
                let gd = self.dyn_geom(k, vi, ei);
                let dl = self.lane(staff, dside, LaneKind::Dynamics);
                // What stands at this note in the dynamics lane, its own: (left, right, chain).
                let mut here: Option<(f32, f32, usize)> = None;
                // Equal dynamics another voice drew at this moment stand in for this event's
                // own: their extent (left, right), never their chain.
                let mut stand: Option<(f32, f32)> = None;
                let moment = (k, e.onset, e.grace_before);
                // Where bar lines run through the lane's gap: the ink of its dynamics starts
                // after the bar line before the measure and ends before the one after it. The
                // spacing keeps that room ([`edge_rods`]); this holds a dynamic that hangs
                // from no column (a whole-bar rest's in a measure without columns).
                let (clear_from, clear_to) = if faces_joined(piece, staff, dside) {
                    (self.bar_right_before(k).map(|x| x + DYNAMIC_BAR_PAD), view.measure(k).map(|mp| mp.bar_x - DYNAMIC_BAR_PAD))
                } else {
                    (None, None)
                };
                for (mi, m) in e.marks.iter().enumerate() {
                    let Mark::Dynamic(s) = m else { continue };
                    if here.is_none() {
                        if let Some(d) = self.lanes[dl].dynamics.iter().find(|d| d.text == *s && d.moment == moment) {
                            stand = Some(stand.map_or((d.x0, d.x1), |t| (t.0.min(d.x0), t.1.max(d.x1))));
                            continue;
                        }
                    }
                    // After a dynamic of this note (or the other voice's equal one), its ink
                    // [`ONE_NOTE_GAP`] after that one's.
                    let after = |r: f32| r + ONE_NOTE_GAP - dynamic_extent(self.font, s).0;
                    let mut cx = here.map(|h| h.1).or(stand.map(|t| t.1)).map_or(gd.cx, after);
                    if let Some(from) = clear_from.filter(|_| here.is_none() && stand.is_none()) {
                        cx = cx.max(from - dynamic_extent(self.font, s).0);
                    }
                    let addr = self.mark_addr(k, vi, ei, mi);
                    let (shapes, x0, x1, boxes) = self.dynamic_shapes(s, cx, gd.element, addr);
                    let chain = match here {
                        Some(h) => h.2,
                        None => self.new_chain(),
                    };
                    // It moves right for its row no further than the bar line allows.
                    let nudge = clear_to.map_or(NUDGE, |to| NUDGE.min(to - x1).max(0.0));
                    self.lanes[dl].objs.push(Obj { boxes, ..Obj::new(shapes, chain, nudge) });
                    self.lanes[dl].dynamics.push(Drawn { text: s.clone(), moment, x0, x1, chain, voice: pv });
                    here = Some((here.map_or(x0, |h| h.0), x1, chain));
                }
                // A spacer of a `<< \\ >>` branch without dynamics of its own, at the moment of
                // those another branch of its stream drew: they stand here as its own, so a
                // spanner ending here ends before them and joins their row, and one starting
                // here starts after them on it (`\< f \>` written beside the held note).
                if here.is_none() && stand.is_none() && e.kind == EventKind::Spacer && e.sub > 0 && !e.marks.iter().any(|m| matches!(m, Mark::Dynamic(_))) {
                    let beside: Vec<&Drawn> = self.lanes[dl].dynamics.iter().filter(|d| d.voice == pv && d.moment == moment).collect();
                    if let Some(last) = beside.last() {
                        let x0 = beside.iter().map(|d| d.x0).fold(f32::INFINITY, f32::min);
                        here = Some((x0, last.x1, last.chain));
                    }
                }
                let has_end = e.marks.iter().any(|m| matches!(m, Mark::HairpinEnd));
                // The spanners this event ends: several when the stream ends its branches'.
                let mut ended = Vec::new();
                open.retain(|o| {
                    let ends = o.end == Some((k, vi, ei));
                    if ends {
                        ended.push(o.clone());
                    }
                    !ends
                });
                // The left edge of what stands at this note, own or standing in.
                let left = match (here, stand) {
                    (Some(h), Some(t)) => Some(h.0.min(t.0)),
                    (Some(h), None) => Some(h.0),
                    (None, Some(t)) => Some(t.0),
                    (None, None) => None,
                };
                // One spanner at most joins the dynamic here: two in one row would overlap.
                let mut joined = false;
                let starts_here = starting.contains_key(&(k, vi, ei));
                // With nothing standing here, the spanner drawn up to this note: its right end,
                // its chain and whether it is a hairpin, for a spanner starting here (the joint
                // of a swell).
                let mut joint: Option<(f32, usize, bool)> = None;
                for o in ended {
                    // With nothing standing here, on a combined staff: a hidden twin ends where
                    // its printed twin's spanner ends, and any other spanner where one of the
                    // other player ending here would, unless that is a `\!` alone (before the
                    // other's dynamic or note, never running into it), so the two players' equal
                    // spanners end alike and are drawn once. In a `<< \\ >>` branch the same
                    // with the other branches of its stream.
                    let twin = if left.is_none() && (combined || e.sub > 0) {
                        self.twin_end(k, staff, pv, e, combined).filter(|t| e.kind == EventKind::Spacer || !t.1).map(|t| t.0)
                    } else {
                        None
                    };
                    // At the note's right edge for `\!` alone; before the note when the next
                    // spanner starts at it.
                    let alone = if has_end && !starts_here { gd.right } else { gd.left - HAIRPIN_GAP };
                    let mut x_end = match (left, twin) {
                        (Some(x0), _) => x0 - HAIRPIN_GAP,
                        (None, Some(t)) => t,
                        (None, None) => alone,
                    };
                    // Only another voice's dynamic stands here: it may get another row.
                    let mut whole = (here.is_none() && (stand.is_some() || twin.is_some())).then_some(alone);
                    if e.onset.is_zero() && k > o.measure {
                        if let Some(bx) = self.bar_before(k) {
                            x_end = x_end.min(bx - HAIRPIN_GAP);
                            whole = whole.map(|w| w.min(bx - HAIRPIN_GAP));
                        }
                    }
                    // A continuation that would only reach this line's first note.
                    let stub = o.continued && k == view.first && e.onset.is_zero();
                    let end = SpanEnd::At(k, e.onset);
                    if !stub && self.first_span(&o, end) {
                        let end_at = here.map(|h| (h.2, h.0)).filter(|_| o.lane == dl && !joined);
                        let (met, right) = self.span_obj(&o, x_end, false, end_at);
                        if matches!(o.span, Span::Hairpin { .. }) {
                            if let Some(obj) = self.lanes[o.lane].objs.last_mut() {
                                obj.whole = whole;
                            }
                        }
                        if met {
                            // The dynamic here joined the spanner's chain: a spanner it
                            // starts continues that chain.
                            here = here.map(|h| (h.0, h.1, o.chain));
                            joined = true;
                        }
                        if left.is_none() && o.lane == dl {
                            let pin = matches!(o.span, Span::Hairpin { .. });
                            joint = Some(joint.map_or((right, o.chain, pin), |j| (j.0.max(right), j.1, j.2 && pin)));
                        }
                    }
                }
                // A hairpin starts after the dynamics here; after the expression text too when
                // that leaves it room ([`Stage::span_obj`]).
                let bare = here.or(stand.map(|t| (t.0, t.1, 0))).map_or(gd.left, |h| h.1 + HAIRPIN_GAP);
                let mut texts = Vec::new();
                // Expression text joins the dynamics (after a dynamic on the same note); other
                // text has its own lane.
                for (mi, m) in e.marks.iter().enumerate() {
                    let Mark::Text { runs, side } = m else { continue };
                    let addr = self.mark_addr(k, vi, ei, mi);
                    let tside = if *side == Side::Below { Dir::Down } else { Dir::Up };
                    let shapes = |x: f32| -> (Shapes, f32) {
                        let line = runs_shapes(runs, x, TEXT_SIZE).into_iter().map(|s| (s, Role::Text, g.element, addr)).collect();
                        wrap_marks(line, runs.len(), runs_width(runs, TEXT_SIZE), view.width - x, tside)
                    };
                    if tside == dside && (expression(runs) || tside == Dir::Down) {
                        let (x, chain) = match (here, stand) {
                            (Some((_, x1, c)), _) => (x1 + 0.5, c),
                            (None, Some((_, x1))) => (x1 + 0.5, self.new_chain()),
                            (None, None) => (g.left, self.new_chain()),
                        };
                        texts.push(self.lanes[dl].objs.len());
                        let (shapes, w) = shapes(x);
                        self.lanes[dl].objs.push(Obj::new(shapes, chain, NUDGE));
                        here = Some((here.map_or(x, |h| h.0), x + w, chain));
                    } else {
                        // It stands with its note, on the other staff after a `\change Staff`;
                        // the dynamics keep to the staff of their hand.
                        let tl = self.lane(piece.staff_of(pv, e).min(piece.staves.len().saturating_sub(1)), tside, LaneKind::Texts);
                        let chain = self.new_chain();
                        self.lanes[tl].objs.push(Obj::new(shapes(g.left).0, chain, NUDGE));
                    }
                }
                if let Some(sp) = starting.get(&(k, vi, ei)) {
                    let (x, chain) = match (here, stand) {
                        (Some((_, x1, c)), _) => (x1 + HAIRPIN_GAP, c),
                        (None, Some((_, x1))) => (x1 + HAIRPIN_GAP, self.new_chain()),
                        // After a spanner that ended before this note: the same chain (one
                        // row), [`HAIRPIN_GAP`] of white at the joint. A hairpin drawn at its
                        // least length may end at this note or past it (a swell on short
                        // spacers under a held note where [`Stage::spread_spacers`] found too
                        // little room): the spanner starts after it and keeps the gap and the
                        // row.
                        (None, None) => match joint {
                            Some((right, c, true)) => (gd.left.max(right + HAIRPIN_GAP), c),
                            Some((right, c, false)) if right <= gd.left - HAIRPIN_GAP / 2.0 => (gd.left, c),
                            // A hairpin on a spacer that starts within [`HAIRPIN_GAP`] after the
                            // dynamic before it in its stream ([`prior_dynamic`]): after it, on its
                            // chain (one row and height, as on that dynamic's own note).
                            _ => {
                                let prior = prior_dynamic(piece, k, vi, ei).filter(|_| matches!(sp.span, Span::Hairpin { .. }));
                                let chain = prior.and_then(|d| {
                                    let moment = (k, events[d].onset, events[d].grace_before);
                                    self.lanes[dl].dynamics.iter().rev().find(|x| x.moment == moment).map(|x| x.chain)
                                });
                                let font = self.font;
                                let right = chain.map(|c| {
                                    let objs = self.lanes[dl].objs.iter().filter(|o| o.chain == c);
                                    (objs.map(|o| shapes_box(&o.shapes, font).x1).fold(f32::NEG_INFINITY, f32::max), c)
                                });
                                match right {
                                    Some((r, c)) if gd.left < r + HAIRPIN_GAP + 0.01 => (r + HAIRPIN_GAP, c),
                                    _ => (gd.left, self.new_chain()),
                                }
                            }
                        },
                    };
                    let addr = self.mark_addr(k, vi, ei, sp.start.3);
                    let at = (k, e.onset);
                    let bare = if texts.is_empty() { x } else { bare };
                    open.push(Open { span: sp.span, lane: dl, x, chain, element: gd.element, addr, measure: k, at, continued: false, end: sp.end, bare, texts });
                }
            }
        }
        let Some(last) = view.measure(view.last) else { return };
        for o in open {
            let ends_at_line = |(k, vi, ei): (usize, usize, usize)| k == view.last + 1 && piece.measures[k].voices[vi].events[ei].onset.is_zero();
            match o.end {
                // Ends with the next line's first note: complete at the bar line.
                Some(at) if ends_at_line(at) => {
                    if self.first_span(&o, SpanEnd::LineEnd(false)) {
                        self.span_obj(&o, last.bar_x - HAIRPIN_GAP, false, None);
                    }
                }
                Some(_) => {
                    if self.first_span(&o, SpanEnd::LineEnd(true)) {
                        self.span_obj(&o, last.bar_x, true, None);
                    }
                }
                // Nothing ends it: complete at the bar line of its own measure, never on a
                // later line (a warning says so, [`super::unterminated`]).
                None => {
                    let x = view.measure(o.measure).map_or(last.bar_x, |m| m.bar_x);
                    if self.first_span(&o, SpanEnd::Unended) {
                        self.span_obj(&o, x - HAIRPIN_GAP, false, None);
                    }
                }
            }
        }
    }

    /// Where a spanner of voice `pv` ending at its event `e` on staff `staff` ends as one ending
    /// at the printed event of another voice of the staff at the same moment that carries a
    /// dynamic mark (on a combined staff: for the spacer of a hidden twin, [`crate::combine`], or
    /// an event with no dynamic of its own drawn), or, for an event of a `<< \\ >>` branch, at
    /// such an event of another branch of its stream; so an equal spanner of that voice is drawn
    /// once and none runs into the other's dynamic: before its first dynamic, at its right edge
    /// for a `\!` alone (`true`), else before it; `None` when no such event stands there.
    fn twin_end(&mut self, k: usize, staff: usize, pv: usize, e: &Event, combined: bool) -> Option<(f32, bool)> {
        let piece = self.view.ctx.piece;
        for (vi, vm) in piece.measures[k].voices.iter().enumerate() {
            let other_voice = combined && piece.voices.get(vm.voice).is_some_and(|v| vm.voice != pv && v.staff == staff && !v.pedal);
            let same_stream = vm.voice == pv && e.sub > 0;
            if !other_voice && !same_stream {
                continue;
            }
            let found = vm.events.iter().position(|t| {
                (other_voice || t.sub != e.sub)
                    && t.onset == e.onset
                    && t.grace == e.grace
                    && t.kind != EventKind::Spacer
                    && t.marks.iter().any(spanner_mark)
            });
            let Some(ti) = found else { continue };
            let t = &vm.events[ti];
            let g = self.dyn_geom(k, vi, ti);
            if let Some(s) = t.marks.iter().find_map(|m| if let Mark::Dynamic(s) = m { Some(s) } else { None }) {
                return Some((g.cx + dynamic_extent(self.font, s).0 - HAIRPIN_GAP, false));
            }
            // A `\!` beside the start of the next spanner ends before the note, as that
            // voice's own does.
            let alone = t.marks.contains(&Mark::HairpinEnd) && !t.marks.iter().any(|m| span_of(m).is_some());
            return Some(if alone { (g.right, true) } else { (g.left - HAIRPIN_GAP, false) });
        }
        None
    }

    /// Whether to draw spanner `o` ending at `end`: one equal to a spanner another voice or
    /// branch drew in its lane (kind, start and end in time, however each ends: `\!`, a dynamic
    /// or the next spanner) is drawn once, as equal dynamics are.
    fn first_span(&mut self, o: &Open, end: SpanEnd) -> bool {
        let key = SpanKey { span: o.span, start: o.at, end };
        let spans = &mut self.lanes[o.lane].spans;
        if spans.contains(&key) {
            return false;
        }
        spans.push(key);
        true
    }

    // ---- part labels

    /// The part labels of this system's events ([`crate::ir::Event::part_label`]): bold text
    /// left-aligned at the note, in the texts lane above its staff. Derived from the event
    /// (`n:<event>/label`).
    fn part_labels(&mut self) {
        let view = self.view;
        let piece = view.ctx.piece;
        for k in view.first..=view.last.min(piece.measures.len().saturating_sub(1)) {
            for (vi, vm) in piece.measures[k].voices.iter().enumerate() {
                for (ei, e) in vm.events.iter().enumerate() {
                    let Some(label) = e.part_label else { continue };
                    let Some(element) = view.ctx.event_element(k, vi, ei) else { continue };
                    let staff = piece.staff_of(vm.voice, e).min(piece.staves.len().saturating_sub(1));
                    let g = self.geom(k, vi, ei);
                    let addr = Addr::derived(Target::Event { element, part: EventPart::Label });
                    let shape = text_shape(part_label_text(label), g.left, TEXT_SIZE, TextStyle::Bold);
                    let lane = self.lane(staff, Dir::Up, LaneKind::Texts);
                    let chain = self.new_chain();
                    self.lanes[lane].objs.push(Obj::new(vec![(shape, Role::Text, g.element, addr)], chain, NUDGE));
                }
            }
        }
    }

    /// Draws a hairpin or spelled-out crescendo from `o` to `x_end` into its lane; `broken`
    /// when it continues on the next line. `end_at` is the chain and left edge of the dynamic
    /// it runs into, whose chain joins the spanner's unless the spanner reaches into it; whether
    /// it did, and the right end of what was drawn. A hairpin that the expression text of its
    /// note leaves less than its least length starts where it would without the text, and the
    /// text takes a chain (a row) of its own.
    fn span_obj(&mut self, o: &Open, x_end: f32, broken: bool, end_at: Option<(usize, f32)>) -> (bool, f32) {
        let mut end_chain = end_at.map(|e| e.0);
        let d = self.font.defaults();
        let mut x0 = o.x;
        let mut right = x0;
        let mut shapes = Vec::new();
        let mid = self.dyn_mid();
        match o.span {
            Span::Hairpin { cresc } => {
                if x_end < x0 + HAIRPIN_MIN_LEN && o.bare < x0 {
                    x0 = o.bare;
                    let chain = self.new_chain();
                    for &i in &o.texts {
                        self.lanes[o.lane].objs[i].chain = chain;
                    }
                }
                let x1 = x_end.max(x0 + HAIRPIN_MIN_LEN);
                right = x1;
                if end_at.is_some_and(|(_, left)| x1 > left - HAIRPIN_GAP / 2.0) {
                    // Its least length reaches the dynamic at its end: that keeps its own row or
                    // moves aside instead of being drawn over (as for a crescendo's word).
                    end_chain = None;
                }
                let full = hairpin_opening(x1 - x0);
                let (mut a, mut b) = if cresc { (0.0, full) } else { (full, 0.0) };
                if o.continued {
                    a = full / 2.0;
                }
                if broken {
                    b = full / 2.0;
                }
                let c = -mid;
                let w = d.hairpin_thickness;
                shapes.push((Shape::Line { x0, y0: c - a / 2.0, x1, y1: c - b / 2.0, width: w }, Role::Hairpin, o.element, o.addr));
                shapes.push((Shape::Line { x0, y0: c + a / 2.0, x1, y1: c + b / 2.0, width: w }, Role::Hairpin, o.element, o.addr));
            }
            Span::Text(kind) => {
                let word = if o.continued { format!("({})", span_word(kind)) } else { span_word(kind).to_string() };
                let w = text_width_em(&word, TextStyle::Italic) * TEXT_SIZE;
                let mut x = x0;
                if o.continued && x_end - x0 < w + 0.6 + DASH {
                    // No room to repeat the word on this line: the dashes alone continue it.
                } else {
                    shapes.push((text_shape(&word, x0, TEXT_SIZE, TextStyle::Italic), Role::Dynamic, o.element, o.addr));
                    x = x0 + w + 0.6;
                    right = x0 + w;
                    if x0 + w > x_end {
                        // The word reaches past the end: the dynamic there keeps its own row
                        // or moves aside instead of being drawn over.
                        end_chain = None;
                    }
                }
                let line = dashes(x, x_end, -mid, DASH, DASH_PERIOD, DASH_WIDTH);
                if let Some(Shape::Line { x1, .. }) = line.last() {
                    right = right.max(*x1);
                }
                shapes.extend(line.into_iter().map(|d| (d, Role::Hairpin, o.element, o.addr)));
            }
        }
        let l = &mut self.lanes[o.lane];
        if let Some(ec) = end_chain {
            if ec != o.chain {
                for obj in &mut l.objs {
                    if obj.chain == ec {
                        obj.chain = o.chain;
                    }
                }
                // The dynamics drawn there join it too, so a hairpin after one finds its chain.
                for dy in &mut l.dynamics {
                    if dy.chain == ec {
                        dy.chain = o.chain;
                    }
                }
            }
        }
        l.objs.push(Obj::new(shapes, o.chain, 0.0));
        (end_chain.is_some(), right)
    }

    // ---- pedal

    fn pedal(&mut self, pv: usize) {
        let view = self.view;
        let piece = view.ctx.piece;
        let staff = piece.voices[pv].staff.min(piece.staves.len().saturating_sub(1));
        let w = self.font.defaults().pedal_line_thickness;
        let ped = self.bbox(smufl::KEYBOARD_PEDAL_PED).unwrap_or_default();
        let mut shapes: Shapes = Vec::new();
        // Each segment belongs to the mark at its start point: the line to the `\sustainOn`
        // that pressed the pedal, a hook or a notch's way in to the `\sustainOff`.
        let flush = |pts: Vec<(f32, f32, Addr)>, shapes: &mut Shapes| {
            for p in pts.windows(2) {
                if (p[1].0 - p[0].0).abs() < 1e-4 && (p[1].1 - p[0].1).abs() < 1e-4 {
                    continue;
                }
                shapes.push((Shape::Line { x0: p[0].0, y0: p[0].1, x1: p[1].0, y1: p[1].1, width: w }, Role::Other, None, p[0].2));
            }
        };
        // The pedal line as points (x, y, address of what follows): y 0 on the line, negative
        // above it.
        let mut run: Option<Vec<(f32, f32, Addr)>> = pedal_held_from(piece, pv, view.first)
            .map(|(k, vi, ei, mi)| vec![(view.line_start, 0.0, self.mark_addr(k, vi, ei, mi))]);
        for k in view.first..=view.last {
            let Some(vi) = bar_of(piece, k, pv) else { continue };
            let events = &piece.measures[k].voices[vi].events;
            for ei in time_order(events) {
                let e = &events[ei];
                let off = e.marks.iter().position(|m| matches!(m, Mark::SustainOff));
                let on = e.marks.iter().position(|m| matches!(m, Mark::SustainOn));
                if off.is_none() && on.is_none() {
                    continue;
                }
                let x = self.x_at(k, e.onset);
                let off_addr = off.map(|i| self.mark_addr(k, vi, ei, i));
                let on_addr = on.map(|i| self.mark_addr(k, vi, ei, i));
                run = match (run.take(), off_addr, on_addr) {
                    // A change: a notch with its apex at the new depression.
                    (Some(mut pts), Some(oa), Some(na)) => {
                        let xa = (x - PED_NOTCH).max(pts.last().map_or(x, |p| p.0));
                        pts.extend([(xa, 0.0, oa), (x, -PED_HOOK, na), (x + PED_NOTCH, 0.0, na)]);
                        Some(pts)
                    }
                    // Release: a hook up.
                    (Some(mut pts), Some(oa), None) => {
                        pts.extend([(x, 0.0, oa), (x, -PED_HOOK, oa)]);
                        flush(pts, &mut shapes);
                        None
                    }
                    // Depression: "Ped.", then the line.
                    (None, _, Some(na)) | (Some(_), None, Some(na)) => {
                        let px = x - ped.x0 * PED_SCALE;
                        shapes.push((
                            Shape::Glyph { code: smufl::KEYBOARD_PEDAL_PED, x: px, y: 0.0, scale: PED_SCALE },
                            Role::Other,
                            None,
                            na,
                        ));
                        Some(vec![(px + ped.x1 * PED_SCALE + 0.2, 0.0, na)])
                    }
                    (r, _, _) => r,
                };
            }
        }
        if let Some(mut pts) = run {
            let end = view.measure(view.last).map_or(view.width, |m| m.bar_x);
            let a = pts.last().map_or(Addr::NONE, |p| p.2);
            pts.push((end, 0.0, a));
            flush(pts, &mut shapes);
        }
        if shapes.is_empty() {
            return;
        }
        let l = self.lane(staff, Dir::Down, LaneKind::Pedal);
        let chain = self.new_chain();
        self.lanes[l].objs.push(Obj::new(shapes, chain, 0.0));
    }

    // ---- tempo, rehearsal marks, section labels

    fn tempo_and_marks(&mut self) {
        let view = self.view;
        let piece = view.ctx.piece;
        for k in view.first..=view.last {
            let m = &piece.measures[k];
            let mark = m.mark.as_ref().map(|mk| self.mark_shapes(k, mk));
            match (&m.tempo, mark) {
                // A mark and a tempo at one bar line share a line: the mark, then the tempo
                // (not one stacked over the other, as LilyPond does).
                (Some(t), Some((mut shapes, right))) => {
                    let x = self.tempo_x(k).max(right + 1.0);
                    shapes.extend(self.tempo_shapes(t, x, self.measure_addr(k, MeasurePart::Tempo)));
                    self.lane_obj(LaneKind::Marks, shapes);
                }
                (Some(t), None) => {
                    let x = self.tempo_x(k);
                    let shapes = self.tempo_shapes(t, x, self.measure_addr(k, MeasurePart::Tempo));
                    self.lane_obj(LaneKind::Tempo, shapes);
                }
                (None, Some((shapes, _))) => self.lane_obj(LaneKind::Marks, shapes),
                (None, None) => {}
            }
            for (i, (onset, t)) in m.tempo_changes.iter().enumerate() {
                let x = self.x_at(k, *onset);
                let shapes = self.tempo_shapes(t, x, self.measure_addr(k, MeasurePart::TempoChange(i as u16)));
                self.lane_obj(LaneKind::Tempo, shapes);
            }
        }
    }

    /// Adds a mark to a lane above the top staff the system shows: one chain, each shape an
    /// object of its own, so the mark keeps its padding to the ink under each word, note and
    /// bracket rather than to the box of the whole mark.
    fn lane_obj(&mut self, kind: LaneKind, shapes: Shapes) {
        let l = self.lane(self.view.top, Dir::Up, kind);
        let chain = self.new_chain();
        for shape in shapes {
            self.lanes[l].objs.push(Obj::new(vec![shape], chain, 0.0));
        }
    }

    /// Left edge of a tempo mark: the time signature printed at the measure, else the head or
    /// rest at the measure's first moment on the top staff the system shows (a grace note there
    /// counts), else that moment's column.
    fn tempo_x(&self, k: usize) -> f32 {
        let view = self.view;
        let from = if k == view.first { f32::NEG_INFINITY } else { view.measure(k - 1).map_or(f32::NEG_INFINITY, |m| m.bar_x) };
        let to = view.measure(k).map_or(0.0, |m| m.start);
        let time_sig = view
            .drawn_with(view.top, Role::TimeSignature)
            .map(|it| item_bounds(&it.shape, self.font))
            .filter(|b| b.x0 >= from && b.x0 < to)
            .map(|b| b.x0)
            .fold(f32::INFINITY, f32::min);
        if time_sig.is_finite() {
            return time_sig;
        }
        // The measure's first moment, a rest there as a note (the tempo holds from that
        // moment): never a head later in the bar.
        let first_note = view
            .notes
            .iter()
            .filter(|n| n.measure == k && n.staff == view.top && view.event(n).onset == Frac::ZERO)
            .filter_map(|n| match n.note.rest {
                Some(r) if n.note.heads.is_empty() => Some(n.x + r.x),
                _ => n.note.heads.iter().map(|h| n.x + h.x).reduce(f32::min),
            })
            .fold(f32::INFINITY, f32::min);
        if first_note.is_finite() {
            first_note
        } else {
            self.x_at(k, Frac::ZERO)
        }
    }

    /// A tempo mark from `x`, baseline at y 0: "Andante (♩ = 72)" with the
    /// word in bold and the metronome mark in regular weight, in brackets after a word, without
    /// them alone ("♩ = 96"), the word alone without brackets ("Andante"). The note's head
    /// stands on the baseline; "(" ends where the note begins, a word space separates the word
    /// from "(" and the note (or its dot) from "=". Words wider than the line has room for from `x`
    /// go onto further lines ([`wrap_marks`]).
    fn tempo_shapes(&mut self, t: &Tempo, x: f32, addr: Addr) -> Shapes {
        tempo_shapes_at(self.font, t, x, addr, self.view.width - x).0
    }

    /// A rehearsal mark or section label at the bar line before measure `k`, baseline at y 0;
    /// with its right edge.
    fn mark_shapes(&mut self, k: usize, mark: &RehearsalMark) -> (Shapes, f32) {
        let bar = self.bar_before(k);
        let addr = self.measure_addr(k, MeasurePart::Mark);
        let mut shapes = Vec::new();
        let right = match mark {
            RehearsalMark::Number(n) => {
                let label = rehearsal_letters(*n);
                // The box keeps MARK_BOX_PAD of white around the letters' ink and is centred on
                // the bar line (at a line start it begins at the staff).
                let e = text::extent(&label, MARK_SIZE, TextStyle::Bold);
                let ink = e.ink.unwrap_or(Rect::new(0.0, -0.722 * MARK_SIZE, e.width, 0.0));
                let (bx0, bx1) = match bar {
                    Some(bx) => (bx - (ink.x1 - ink.x0) / 2.0 - MARK_BOX_PAD, bx + (ink.x1 - ink.x0) / 2.0 + MARK_BOX_PAD),
                    None => (0.0, ink.x1 - ink.x0 + 2.0 * MARK_BOX_PAD),
                };
                let x0 = bx0 + MARK_BOX_PAD - ink.x0;
                shapes.push((text_shape(&label, x0, MARK_SIZE, TextStyle::Bold), Role::RehearsalMark, None, addr));
                let t = self.font.defaults().text_enclosure_thickness;
                let (by0, by1) = (ink.y0 - MARK_BOX_PAD, ink.y1 + MARK_BOX_PAD);
                for (a, b, c, d) in [(bx0, by0, bx1, by0), (bx0, by1, bx1, by1), (bx0, by0, bx0, by1), (bx1, by0, bx1, by1)] {
                    // Lines run half a thickness past the corners, so the corners close.
                    let (ex, ey) = if a == c { (0.0, t / 2.0) } else { (t / 2.0, 0.0) };
                    shapes.push((Shape::Line { x0: a - ex, y0: b - ey, x1: c + ex, y1: d + ey, width: t }, Role::RehearsalMark, None, addr));
                }
                bx1
            }
            RehearsalMark::Label(s) => {
                let x = bar.unwrap_or(0.0);
                let line = vec![(text_shape(s, x, LABEL_SIZE, TextStyle::Regular), Role::RehearsalMark, None, addr)];
                let (label, width) = wrap_marks(line, 1, text::measure(s, LABEL_SIZE, TextStyle::Regular), self.view.width - x, Dir::Up);
                shapes = label;
                x + width
            }
        };
        (shapes, right)
    }

    // ---- bar marks

    /// The texts and signs at the bar lines of the system's measures ([`BarMark`]): above the
    /// top staff the system shows, or below its bottom one (`\jump`, `\fine`). A mark at a
    /// measure's start stands at the bar line before it, one at its end at the bar line after
    /// it: a text left-aligned at the start (from the middle of the bar line, as a section
    /// label), right-aligned at the end (ending with the bar line's ink, so it reads as ending
    /// there, or at a sign opening a repeat on its thick line, [`end_edge`]); a sign centred on
    /// the bar line. At a line start a start mark begins at the staff
    /// (no bar line stands there); at a line end an end sign ends with the staff, so both stay
    /// inside the system, and no mark reaches left of the staff. Each mark is one chain of its
    /// own in the lane of its rank ([`LaneKind::BarText`], [`LaneKind::Signs`]).
    fn bar_marks(&mut self) {
        let view = self.view;
        let piece = view.ctx.piece;
        for k in view.first..=view.last {
            let Some(mp) = view.measure(k) else { continue };
            let bar_w = bar_width(view.ctx.bar_after(k, view.last), self.font);
            let line_end = k == view.last;
            let mut ranks: HashMap<(bool, BarMarkSide, BarMarkEdge), u8> = HashMap::new();
            // The count of a repeat ending here, nearest the staff of the texts at this bar line
            // ([`repeat_count`]).
            for (ri, r) in piece.repeats.iter().enumerate() {
                let Some(text) = repeat_count(r, k) else {
                    continue;
                };
                let width = text_width_em(&text, TextStyle::Regular) * TEXT_SIZE;
                let x =
                    mp.bar_x + end_edge(view.ctx.bar_after(k, view.last), bar_w, self.font) - width;
                let addr = Addr::of(Target::Repeat {
                    repeat: ri as u16,
                    part: crate::scene::RepeatPart::End,
                });
                let rank = ranks
                    .entry((false, BarMarkSide::Above, BarMarkEdge::End))
                    .or_insert(0);
                let lane_kind = LaneKind::BarText(*rank);
                *rank += 1;
                let l = self.lane(view.top, Dir::Up, lane_kind);
                let chain = self.new_chain();
                let shape = Shape::Text {
                    text,
                    x,
                    y: 0.0,
                    size: TEXT_SIZE,
                    style: TextStyle::Regular,
                    anchor: TextAnchor::Start,
                };
                self.lanes[l].objs.push(Obj::new(
                    vec![(shape, Role::Volta, None, addr)],
                    chain,
                    0.0,
                ));
            }
            for (i, bm) in piece.measures[k].bar_marks.iter().enumerate() {
                let addr = self.measure_addr(k, MeasurePart::BarMark(i as u16));
                let (mut shapes, width) = self.bar_mark_shapes(bm, addr);
                let x0 = match (bm.edge, bm.align) {
                    (BarMarkEdge::Start, BarMarkAlign::Left) => self.bar_before(k).unwrap_or(0.0),
                    (BarMarkEdge::Start, _) => self.bar_before(k).map_or(0.0, |b| b - width / 2.0),
                    (BarMarkEdge::End, BarMarkAlign::Center) if !line_end => {
                        mp.bar_x + bar_w / 2.0 - width / 2.0
                    }
                    (BarMarkEdge::End, _) => {
                        let kind = view.ctx.bar_after(k, view.last);
                        mp.bar_x + end_edge(kind, bar_w, self.font) - width
                    }
                }
                .max(0.0);
                for (shape, ..) in &mut shapes {
                    translate(shape, x0, 0.0);
                }
                if let (BarMarkEdge::Start, BarMarkContent::Text(runs)) = (bm.edge, &bm.content) {
                    let side = if bm.side == BarMarkSide::Above { Dir::Up } else { Dir::Down };
                    shapes = wrap_marks(shapes, runs.len(), width, view.width - x0, side).0;
                }
                let sign = matches!(bm.content, BarMarkContent::Glyph { .. });
                let rank = ranks.entry((sign, bm.side, bm.edge)).or_insert(0);
                let kind = if sign {
                    LaneKind::Signs(*rank)
                } else {
                    LaneKind::BarText(*rank)
                };
                *rank += 1;
                let (staff, side) = match bm.side {
                    BarMarkSide::Above => (view.top, Dir::Up),
                    BarMarkSide::Below => (view.bottom, Dir::Down),
                };
                let l = self.lane(staff, side, kind);
                let chain = self.new_chain();
                for shape in shapes {
                    self.lanes[l].objs.push(Obj::new(vec![shape], chain, 0.0));
                }
            }
        }
    }

    /// A bar mark from x 0, baseline at y 0, with its width ([`bar_mark_width`]).
    fn bar_mark_shapes(&mut self, bm: &BarMark, addr: Addr) -> (Shapes, f32) {
        let width = bar_mark_width(self.font, bm);
        let shapes = match &bm.content {
            BarMarkContent::Text(runs) => runs_shapes(runs, 0.0, TEXT_SIZE * bm.size)
                .into_iter()
                .map(|s| (s, Role::TextMark, None, addr))
                .collect(),
            &BarMarkContent::Glyph { code, count } => {
                let s = SIGN_SCALE * bm.size;
                let b = self.bbox(code).unwrap_or_default();
                let w = (b.x1 - b.x0) * s;
                (0..count)
                    .map(|j| {
                        let x = f32::from(j) * (w + SIGN_GAP * bm.size) - b.x0 * s;
                        // The glyph's foot on the baseline.
                        (
                            Shape::Glyph {
                                code,
                                x,
                                y: -b.y1 * s,
                                scale: s,
                            },
                            Role::RehearsalMark,
                            None,
                            addr,
                        )
                    })
                    .collect()
            }
        };
        (shapes, width)
    }

    // ---- placing lanes

    /// The right end that hairpin `o` of `lane` gets where it stopped short for another voice's
    /// dynamic ([`Obj::whole`]) and that dynamic went to another row: `whole`, or
    /// [`HAIRPIN_GAP`] before what stands at the hairpin's height until there, of the lane
    /// (`items` where `placed` put them) or of the `ink` drawn before it; `None` where that
    /// makes it no longer.
    fn lengthen(&self, lane: &Lane, o: &Obj, whole: f32, items: &[LaneItem], placed: &[Placed], ink: &[Rect]) -> Option<f32> {
        let own = shapes_box(&o.shapes, self.font);
        let me = items.iter().position(|i| i.chain == o.chain && i.x0 == own.x0 && i.x1 == own.x1)?;
        let (near, far) = (placed[me].base + items[me].near - PASS_PAD, placed[me].base + items[me].far + PASS_PAD);
        let beside = items.iter().zip(placed).enumerate().filter(|&(k, _)| k != me).map(|(_, (i, p))| (i.x0 + p.dx, i.x1 + p.dx, p.base + i.near, p.base + i.far));
        let drawn = ink.iter().map(|b| {
            let (n, f) = out_range(b, lane.side);
            (b.x0, b.x1, n, f)
        });
        let end = beside
            .chain(drawn)
            .filter(|&(_, x1, n, f)| x1 > own.x1 && n < far && f > near)
            .map(|(x0, ..)| x0 - HAIRPIN_GAP)
            .fold(whole, f32::min);
        (end > own.x1 + 0.1).then_some(end)
    }

    fn place(&mut self, lane: &Lane) {
        if lane.objs.is_empty() {
            return;
        }
        let side = lane.side;
        // One item per placement box; `first[k]` is the first item of object k (the items of
        // one object share its chain, so they share one place).
        let mut items: Vec<LaneItem> = Vec::new();
        let mut first = Vec::with_capacity(lane.objs.len());
        // No item moves right into the room the line keeps at its end ([`line_end_reach`]): one
        // that would goes to another row.
        let room = self.view.width - LINE_END_PAD;
        for o in &lane.objs {
            first.push(items.len());
            // The words of a mark (a tempo's bold words), as opposed to its note and number.
            let word = o.shapes.iter().any(|(s, ..)| matches!(s, Shape::Text { style: TextStyle::Bold, .. }));
            let own = [shapes_box(&o.shapes, self.font)];
            let boxes: &[Rect] = if o.boxes.is_empty() { &own } else { &o.boxes };
            for b in boxes {
                let (near, far) = out_range(b, side);
                let nudge = o.nudge.min(room - b.x1).max(0.0);
                items.push(LaneItem { x0: b.x0, x1: b.x1, near, far, staff_near: o.staff_near.unwrap_or(near), chain: o.chain, nudge, word });
            }
        }
        let style = match lane.kind {
            LaneKind::Dynamics => DYNAMICS,
            LaneKind::Texts => TEXTS,
            LaneKind::Pedal => PEDAL,
            LaneKind::Tempo => TEMPO,
            LaneKind::Marks => SYSTEM_MARKS,
            LaneKind::BarText(_) | LaneKind::Signs(_) => BAR_MARKS,
        };
        let edge = self.staff_edge(lane.staff, side);
        let ink = lane.objs.iter().any(|o| o.whole.is_some()).then(|| self.outlines[lane.staff].boxes().to_vec());
        let placed = place_lane(&mut self.outlines[lane.staff], side, edge, &items, &style);
        // A bar mark keeps TEXT_GAP from the marks of the lanes after it as well: they see it
        // that much wider.
        let widen =
            matches!(lane.kind, LaneKind::BarText(_) | LaneKind::Signs(_)).then_some(TEXT_GAP);
        for (o, &k) in lane.objs.iter().zip(&first) {
            let p = placed[k];
            let dy = y_of(p.base, side);
            let end = match (o.whole, &ink) {
                (Some(whole), Some(ink)) => self.lengthen(lane, o, whole, &items, &placed, ink),
                _ => None,
            };
            for (shape, role, element, addr) in &o.shapes {
                let mut s = shape.clone();
                if let (Some(end), Shape::Line { x1, .. }) = (end, &mut s) {
                    *x1 = end;
                }
                translate(&mut s, p.dx, dy);
                if end.is_some() {
                    let b = item_bounds(&s, self.font);
                    self.outlines[lane.staff].add(b);
                }
                if let Some(w) = widen {
                    let b = item_bounds(&s, self.font);
                    self.outlines[lane.staff].add(Rect::new(b.x0 - w, b.y0, b.x1 + w, b.y1));
                }
                self.push(lane.staff, s, *role, *element, *addr);
            }
        }
    }
}

/// [`Stage::tempo_shapes`] from `x` with `room` for its lines, with its right edge (the advance of its last text, as the
/// checks measure texts).
fn tempo_shapes_at(font: &Font, t: &Tempo, x: f32, addr: Addr, room: f32) -> (Shapes, f32) {
    let (shapes, right) = tempo_line(font, t, x, addr);
    // The metronome mark stays in one piece.
    let words = usize::from(t.text.as_deref().is_some_and(|w| !w.trim().is_empty()));
    let (shapes, width) = wrap_marks(shapes, words, right - x, room, Dir::Up);
    (shapes, x + width)
}

/// A tempo mark on one line ([`tempo_shapes_at`]).
fn tempo_line(font: &Font, t: &Tempo, x: f32, addr: Addr) -> (Shapes, f32) {
    let mut shapes = Vec::new();
    let mut x = x;
    let space = text::measure(" ", TEMPO_SIZE, TextStyle::Regular);
    let word = t.text.as_deref().map(str::trim).filter(|w| !w.is_empty());
    let Some((unit, rate)) = &t.beat else {
        // The text alone.
        let Some(w) = word else { return (shapes, x) };
        shapes.push((text_shape(w, x, TEMPO_SIZE, TextStyle::Bold), Role::Tempo, None, addr));
        return (shapes, x + text::measure(w, TEMPO_SIZE, TextStyle::Bold));
    };
    if let Some(w) = word {
        shapes.push((text_shape(w, x, TEMPO_SIZE, TextStyle::Bold), Role::Tempo, None, addr));
        x += text::measure(w, TEMPO_SIZE, TextStyle::Bold) + space;
        shapes.push((text_shape("(", x, TEMPO_SIZE, TextStyle::Regular), Role::Tempo, None, addr));
        x += text::measure("(", TEMPO_SIZE, TextStyle::Regular);
    }
    let code = metronome_note(unit.base);
    let b = font.bbox(code).unwrap_or_default();
    let s = METRONOME_SCALE;
    // The glyph's foot (its head's) on the baseline.
    let gy = -b.y1 * s;
    shapes.push((Shape::Glyph { code, x: x - b.x0 * s, y: gy, scale: s }, Role::Tempo, None, addr));
    let head = font.bbox(metronome_head(unit.base)).map_or(b.x1 - b.x0, |h| h.x1 - h.x0);
    let mut right = x + (b.x1 - b.x0) * s;
    let mut dot_x = (x + (head + METRONOME_DOT_GAP) * s).max(if unit.base >= 3 { right + METRONOME_FLAG_DOT_GAP * s } else { f32::NEG_INFINITY });
    for _ in 0..unit.dots {
        let db = font.bbox(MET_AUGMENTATION_DOT).unwrap_or_default();
        shapes.push((Shape::Glyph { code: MET_AUGMENTATION_DOT, x: dot_x - db.x0 * s, y: gy, scale: s }, Role::Tempo, None, addr));
        right = right.max(dot_x + (db.x1 - db.x0) * s);
        dot_x += (db.x1 - db.x0 + METRONOME_DOT_GAP / 2.0) * s;
    }
    let bpm = match rate {
        TempoRate::One(n) => n.to_string(),
        TempoRate::Range(lo, hi) => {
            let s = range_space();
            format!("{lo}{s}\u{2013}{s}{hi}")
        }
    };
    let rest = if word.is_some() { format!("= {bpm})") } else { format!("= {bpm}") };
    let rx = right + space;
    let end = rx + text::measure(&rest, TEMPO_SIZE, TextStyle::Regular);
    shapes.push((text_shape(&rest, rx, TEMPO_SIZE, TextStyle::Regular), Role::Tempo, None, addr));
    (shapes, end)
}

/// The space on either side of the en dash of a tempo range ("♩ = 60 – 70"): a thin space
/// (U+2009) sets the dash apart from both numbers without the gap of a word space, so the range
/// reads as one value; where the text font has none (TeX Gyre Schola has not), its narrowest
/// space, the word space, rather than a gap left blank.
fn range_space() -> &'static str {
    if text::missing("\u{2009}", TextStyle::Regular).is_empty() {
        "\u{2009}"
    } else {
        " "
    }
}

/// Right edge of a rehearsal mark or section label from the bar line it stands at, as
/// [`Stage::mark_shapes`] draws it (a boxed letter centred on the bar line).
fn mark_right(mark: &RehearsalMark, room: f32) -> f32 {
    match mark {
        RehearsalMark::Number(n) => {
            let e = text::extent(&rehearsal_letters(*n), MARK_SIZE, TextStyle::Bold);
            let ink = e.ink.unwrap_or(Rect::new(0.0, -0.722 * MARK_SIZE, e.width, 0.0));
            (ink.x1 - ink.x0) / 2.0 + MARK_BOX_PAD
        }
        RehearsalMark::Label(s) => {
            let run = TextRun { text: s.clone(), style: TextStyle::Regular };
            wrapped_width(&[run], LABEL_SIZE, room)
        }
    }
}

/// White kept between the ink of a text and the end of the line it would reach past.
const LINE_END_PAD: f32 = 0.5;

/// Width of a bar mark as [`Stage::bar_mark_shapes`] draws it: a text's advance, or its signs
/// side by side.
fn bar_mark_width(font: &Font, bm: &BarMark) -> f32 {
    match &bm.content {
        BarMarkContent::Text(runs) => runs_width(runs, TEXT_SIZE * bm.size),
        &BarMarkContent::Glyph { code, count } => {
            let s = SIGN_SCALE * bm.size;
            let w = font.bbox(code).map_or(0.0, |b| b.x1 - b.x0) * s;
            let n = f32::from(count);
            n * w + (n - 1.0).max(0.0) * SIGN_GAP * bm.size
        }
    }
}

/// Where a text at the end of a measure ends, from the bar line's left edge (`bar_w` wide): with
/// the bar line's ink, so it reads as ending there; at a sign that opens a repeat (`.|:`,
/// `:|.|:`) on the middle of its thick line, the axis between the music that ends and the repeat
/// that starts, so it stays clear of the dots that belong to the next bar.
fn end_edge(kind: crate::ir::BarLine, bar_w: f32, font: &Font) -> f32 {
    if !kind.starts_repeat() {
        return bar_w;
    }
    let (pieces, w) = super::spacing::bar_pieces(kind, font);
    pieces
        .iter()
        .find(|p| p.0 == super::spacing::BarPiece::Thick)
        .map_or(w, |p| p.1 + p.2 / 2.0)
}

/// Room for the texts at the end of measure `k` (`\textEndMark`, `\jump`, "Fine"), as rods to
/// the body's end ([`super::spacing::add_edge_rods`]): the body at least as wide as the text
/// and a [`TEXT_GAP`] before it. Right-aligned with the bar line after the measure
/// ([`Stage::bar_marks`]), such a text then stays inside its bar: where the measure starts a
/// line it cannot reach left of the staff (it would be pushed right, past its own bar line),
/// and elsewhere it does not reach over the bar line before it, where it would read as that
/// bar line's text and push a text standing there ("Fine") into another row.
pub fn bar_mark_rods(piece: &Piece, k: usize, font: &Font) -> Vec<(Option<usize>, f32)> {
    let Some(m) = piece.measures.get(k) else {
        return Vec::new();
    };
    let counts = piece.repeats.iter().filter_map(|r| repeat_count(r, k));
    m.bar_marks
        .iter()
        .filter(|bm| bm.edge == BarMarkEdge::End && matches!(bm.content, BarMarkContent::Text(_)))
        .map(|bm| (None, bar_mark_width(font, bm) + TEXT_GAP))
        .chain(counts.map(|t| {
            (
                None,
                text_width_em(&t, TextStyle::Regular) * TEXT_SIZE + TEXT_GAP,
            )
        }))
        .collect()
}

/// The count of repeat `r` over its closing sign at the end of measure `k` ("3×"), where `r`
/// is played three times or more without endings and its
/// repeated music ends with `k`: without it the sign says "play twice". An ending's number says
/// its passes, so a repeat with endings has none. [`Stage::bar_marks`] sets it as a text at the
/// end of the measure, upright at the text size, an instruction like the others at a bar line,
/// nearest the staff of them as it qualifies the sign under it: right-aligned with the sign (in
/// `:|.|:` with the middle of the thick line, the axis between the repeat that ends and the one
/// that starts), kept inside its bar by [`bar_mark_rods`]; tempo and rehearsal marks at that
/// bar line stand above it, as above a text mark.
pub fn repeat_count(r: &crate::ir::Repeat, k: usize) -> Option<String> {
    (r.body_last == k && r.endings.is_empty() && r.times >= 3)
        .then(|| format!("{}\u{00D7}", r.times))
}

/// How far the texts of measure `k` reach right, for the room [`super::breaking::line_tail`]
/// keeps at a line's end, so they end by the staff lines: (where it hangs from; extent
/// from there to the ink's right edge plus [`LINE_END_PAD`]). A rehearsal mark or section label
/// stands at the bar line before the body, a tempo beside it after one, else at the bar's first
/// moment ([`Stage::tempo_x`]); a tempo change at its onset's column; the rows of dynamics and
/// texts at their notes ([`lane_extents`], a `cresc.` word starting there included), and those
/// of whole-bar rests at the bar's first moment or the centred rest ([`rest_reach`]). Each
/// anchor is at or right of where the text starts. A text wider than `room`, the width of the
/// music on a line, counts as wide as its lines are ([`wrap_marks`]).
pub fn line_end_reach(piece: &Piece, k: usize, cols: &MeasureColumns, room: f32, font: &Font) -> Vec<(ReachFrom, f32)> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let mut out = Vec::new();
    let col_at = |onset: Frac| cols.columns.iter().position(|c| c.grace == 0 && c.onset >= onset).map_or(ReachFrom::Start, ReachFrom::Column);
    let tempo_w = |t: &Tempo| tempo_shapes_at(font, t, 0.0, Addr::NONE, room).1 + LINE_END_PAD;
    let mark = m.mark.as_ref().map(|mk| mark_right(mk, room));
    if let Some(r) = mark {
        out.push((ReachFrom::Start, r + LINE_END_PAD));
    }
    // A text or sign at the bar line before the measure: from there, left-aligned or centred
    // ([`Stage::bar_marks`]). One at the measure's end ends with its bar line.
    for bm in m
        .bar_marks
        .iter()
        .filter(|bm| bm.edge == BarMarkEdge::Start)
    {
        let w = match &bm.content {
            BarMarkContent::Text(runs) => wrapped_width(runs, TEXT_SIZE * bm.size, room),
            BarMarkContent::Glyph { .. } => bar_mark_width(font, bm),
        };
        let reach = if bm.align == BarMarkAlign::Center {
            w / 2.0
        } else {
            w
        };
        out.push((ReachFrom::Start, reach + LINE_END_PAD));
    }
    if let Some(t) = &m.tempo {
        let w = tempo_w(t);
        if let Some(r) = mark {
            out.push((ReachFrom::Start, r + 1.0 + w));
        }
        if k == 0 || m.time_change {
            // From the time signature printed before the body ([`Stage::tempo_x`]): it begins
            // its width and the white after it before the body start, [`HEADER_TAIL_TIME`] in
            // the first bar (a line start), at least [`CHANGE_TAIL_TIME`] at a change.
            let (_, sig) = time_glyphs(&m.time, font);
            let white = if k == 0 { HEADER_TAIL_TIME } else { CHANGE_TAIL_TIME.min(HEADER_TAIL_TIME) };
            out.push((ReachFrom::Start, (w - sig - white).max(0.0)));
        } else {
            out.push((col_at(Frac::ZERO), w));
        }
    }
    for (onset, t) in &m.tempo_changes {
        out.push((col_at(*onset), tempo_w(t)));
    }
    out.extend(super::ottavas::line_end_reach(piece, k, cols, font));
    for e in lane_extents(piece, k, cols, room, font) {
        out.push((ReachFrom::Column(e.column), e.ink + LINE_END_PAD));
    }
    for (from, ink) in rest_reach(piece, k, cols, room, font) {
        out.push((from, ink + LINE_END_PAD));
    }
    out
}

/// Width of the word of a spelled-out crescendo that event `e` starts ([`spanners`]: its last
/// start opens), `None` when it starts none or a hairpin.
fn span_word_width(e: &Event) -> Option<f32> {
    match e.marks.iter().rev().find_map(span_of)? {
        Span::Text(kind) => Some(text_width_em(span_word(kind), TextStyle::Italic) * TEXT_SIZE),
        Span::Hairpin { .. } => None,
    }
}

/// How far the dynamics, texts and spelled-out crescendo words of the whole-bar rests of
/// measure `k` reach right, as [`Stage::dynamics_and_texts`] draws them: the dynamics, and
/// what follows them in their row, at the bar's first moment ([`Stage::dyn_geom`]); a text
/// with no dynamic before it, a text of the texts lane and a part label at the centred rest
/// (from its left, 0.75 left of the body's middle, [`Stage::geom`]), and what follows it.
fn rest_reach(piece: &Piece, k: usize, cols: &MeasureColumns, room: f32, font: &Font) -> Vec<(ReachFrom, f32)> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let c0 = cols.columns.iter().position(|c| c.grace == 0 && c.onset.is_zero());
    let first = c0.map_or(ReachFrom::Start, ReachFrom::Column);
    let black = font.bbox(smufl::NOTEHEAD_BLACK).map_or(1.18, |b| b.x1 - b.x0);
    let mut out = Vec::new();
    for r in &cols.measure_rests {
        let Some(vm) = m.voices.get(r.voice) else { continue };
        let Some(e) = vm.events.get(r.event) else { continue };
        if piece.voices.get(vm.voice).is_some_and(|v| v.pedal) {
            continue;
        }
        // The first moment on the rest's staff: a head there, else a rest, else a black head's
        // width from the column.
        let at: Vec<&NoteLayout> = c0.map_or(Vec::new(), |c| cols.columns[c].notes.iter().filter(|n| n.staff == r.staff).collect());
        let (left, cx) = at.iter().find(|n| !n.heads.is_empty()).or(at.first()).map_or((0.0, black / 2.0), |n| note_centre(n));
        let dside = dynamics_side(piece, vm.voice, k);
        // What stands in the dynamics row: where it hangs from, and its right edge.
        let mut here: Option<(ReachFrom, f32)> = None;
        for mk in &e.marks {
            if let Mark::Dynamic(s) = mk {
                let (a, b) = dynamic_extent(font, s);
                here = Some(here.map_or((first, cx + b), |(f, x)| (f, x + ONE_NOTE_GAP + (b - a))));
            }
        }
        for mk in &e.marks {
            let Mark::Text { runs, side } = mk else { continue };
            let tside = if *side == Side::Below { Dir::Down } else { Dir::Up };
            let w = wrapped_width(runs, TEXT_SIZE, room);
            if tside == dside && (expression(runs) || tside == Dir::Down) {
                here = Some(here.map_or((ReachFrom::Middle, w - 0.75), |(f, x)| (f, x + 0.5 + w)));
            } else {
                out.push((ReachFrom::Middle, w - 0.75));
            }
        }
        if let Some(label) = e.part_label {
            out.push((ReachFrom::Middle, text_width_em(part_label_text(label), TextStyle::Bold) * TEXT_SIZE - 0.75));
        }
        if let Some(w) = span_word_width(e) {
            let (f, x) = here.map_or((first, left), |(f, x)| (f, x + HAIRPIN_GAP));
            here = Some((f, x + w));
        }
        out.extend(here);
    }
    out
}

/// The left edge of a note or rest of a column and the centre its dynamics stand on, relative
/// to the column ([`Stage::geom`]).
fn note_centre(n: &NoteLayout) -> (f32, f32) {
    if n.heads.is_empty() {
        let r = n.rest.map_or(0.0, |r| r.x);
        return (r, r + 0.6);
    }
    let main: Vec<_> = n.heads.iter().filter(|h| !h.displaced).collect();
    let l = main.iter().map(|h| h.x).fold(f32::INFINITY, f32::min);
    let r = main.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max);
    if l.is_finite() {
        (n.heads.iter().map(|h| h.x).fold(f32::INFINITY, f32::min), (l + r) / 2.0)
    } else {
        (0.0, 0.6)
    }
}

/// The side of a script on a note when the source does not force one: the voice's side in a
/// staff with several voices, else its home side.
fn script_side(n: &NoteLayout, home: Home, side: Side) -> Dir {
    match side {
        Side::Above => return Dir::Up,
        Side::Below => return Dir::Down,
        Side::Auto => {}
    }
    if let Some(d) = head_side(n, SCRIPT_ROOM).or(n.voice_dir) {
        return d;
    }
    match home {
        Home::Above => Dir::Up,
        Home::Head => match n.stem {
            Some(s) => opposite(s.dir),
            None => {
                // A stemless note: the side its stem would point away from.
                let (lo, hi) = n.heads.iter().fold((i32::MAX, i32::MIN), |(a, b), h| (a.min(h.pos), b.max(h.pos)));
                if n.heads.is_empty() || lo + hi >= 0 {
                    Dir::Up
                } else {
                    Dir::Down
                }
            }
        },
    }
}

/// The text of a part label.
pub fn part_label_text(label: PartLabel) -> &'static str {
    match label {
        PartLabel::ADue => "a2",
        PartLabel::First => "1.",
        PartLabel::Second => "2.",
    }
}

/// Dashes `dash` long every `period` along `y` from `x0`, as many as end by `x1`, `width` thick.
pub(crate) fn dashes(x0: f32, x1: f32, y: f32, dash: f32, period: f32, width: f32) -> Vec<Shape> {
    let mut out = Vec::new();
    let mut x = x0;
    while x + dash <= x1 + 1e-3 {
        out.push(Shape::Line { x0: x, y0: y, x1: x + dash, y1: y, width });
        x += period;
    }
    out
}

/// Width of a text of several runs ([`Mark::Text`]) at `size`: each run as set in its style,
/// one word space between runs, in the style of the run before it, as a typesetter sets the
/// space after a word in that word's font.
fn runs_width(runs: &[TextRun], size: f32) -> f32 {
    let mut w = 0.0;
    for (i, r) in runs.iter().enumerate() {
        if i > 0 {
            w += text::measure(" ", size, runs[i - 1].style);
        }
        w += text::measure(&r.text, size, r.style);
    }
    w
}

/// The scene texts of a text's runs on one baseline from `x` ([`runs_width`]).
fn runs_shapes(runs: &[TextRun], x: f32, size: f32) -> Vec<Shape> {
    let mut out = Vec::with_capacity(runs.len());
    let mut x = x;
    for (i, r) in runs.iter().enumerate() {
        if i > 0 {
            x += text::measure(" ", size, runs[i - 1].style);
        }
        out.push(text_shape(&r.text, x, size, r.style));
        x += text::measure(&r.text, size, r.style);
    }
    out
}

/// Width of a text's runs, on as many lines as `room` asks for ([`wrap_marks`]).
fn wrapped_width(runs: &[TextRun], size: f32, room: f32) -> f32 {
    let width = runs_width(runs, size);
    if width <= room {
        return width;
    }
    let line = runs_shapes(runs, 0.0, size).into_iter().map(|s| (s, Role::Text, None, Addr::NONE)).collect();
    wrap_marks(line, runs.len(), width, room, Dir::Up).1
}

/// A mark `width` wide from its first shape, kept inside its line: as it is where `room` holds
/// it, else broken at its spaces onto as few even lines as do ([`text::even_lines`]), each from
/// the mark's left edge, the line nearest the staff on `side` on the baseline. The first `texts`
/// shapes are texts whose words may part; the shapes after them (a metronome mark) stay
/// together. A word wider than `room` moves the mark left, back inside the line, as the paper
/// would cut it off. Returns the shapes and the width of the widest line.
fn wrap_marks(shapes: Shapes, texts: usize, width: f32, room: f32, side: Dir) -> (Shapes, f32) {
    if width <= room + 1e-3 || shapes.is_empty() {
        return (shapes, width);
    }
    // The words: (shape, byte range, left, right); the shapes after the texts as one word.
    let mut words: Vec<(usize, (usize, usize), f32, f32)> = Vec::new();
    let mut left = f32::INFINITY;
    let mut skip = WRAP_SKIP;
    for (i, (shape, ..)) in shapes.iter().enumerate().take(texts) {
        let Shape::Text { text: t, x, size, style, .. } = shape else { continue };
        left = left.min(*x);
        skip = super::pages::wrap_skip(*size);
        for (a, b) in text::words(t) {
            let at = |e: usize| x + text::measure(&t[..e], *size, *style);
            words.push((i, (a, b), at(a), at(b)));
        }
    }
    if let Some((Shape::Text { x, .. } | Shape::Glyph { x, .. }, ..)) = shapes.get(texts) {
        left = left.min(*x);
        words.push((texts, (0, 0), *x, left + width));
    }
    let lines = text::even_lines(words.len(), |a, b| words[b].3 - words[a].2, room);
    let widest = lines.iter().map(|&(a, b)| words[b].3 - words[a].2).fold(0.0, f32::max);
    let left = left - (widest - room).max(0.0);
    let mut out = Shapes::new();
    for (l, &(a, b)) in lines.iter().enumerate() {
        let dy = match side {
            Dir::Up => -((lines.len() - 1 - l) as f32) * skip,
            Dir::Down => l as f32 * skip,
        };
        let dx = left - words[a].2;
        let mut k = a;
        while k <= b {
            let (i, (from, _), x, _) = words[k];
            if i == texts {
                for (shape, role, element, addr) in &shapes[texts..] {
                    let mut s = shape.clone();
                    translate(&mut s, dx, dy);
                    out.push((s, *role, *element, *addr));
                }
                break;
            }
            // The words of one text on this line stay one text.
            let end = (k..=b).take_while(|&j| words[j].0 == i).last().unwrap_or(k);
            let (shape, role, element, addr) = &shapes[i];
            if let Shape::Text { text: t, y, size, style, .. } = shape {
                let mut s = text_shape(&t[from..words[end].1 .1], x + dx, *size, *style);
                translate(&mut s, 0.0, y + dy);
                out.push((s, *role, *element, *addr));
            }
            k = end + 1;
        }
    }
    (out, widest)
}

/// An expression text (`dolce`, `sub.`), which joins the dynamics of its note: one that begins
/// in italics, upright bold (an instruction) or bold italics not.
fn expression(runs: &[TextRun]) -> bool {
    runs.first().is_some_and(|r| r.style == TextStyle::Italic)
}

fn text_shape(text: &str, x: f32, size: f32, style: TextStyle) -> Shape {
    Shape::Text { text: text.to_string(), x, y: 0.0, size, style, anchor: TextAnchor::Start }
}

/// Union of the boxes of shapes.
fn shapes_box(shapes: &Shapes, font: &Font) -> Rect {
    let mut it = shapes.iter().map(|(s, ..)| item_bounds(s, font));
    let first = it.next().unwrap_or_default();
    it.fold(first, |a, b| a.union(&b))
}

/// Index of a piece voice's bar in a measure.
fn bar_of(piece: &Piece, k: usize, pv: usize) -> Option<usize> {
    piece.measures.get(k)?.voices.iter().position(|vm| vm.voice == pv)
}

/// Event indices in time order, source order among equal onsets (grace notes stay before
/// their main note).
fn time_order(events: &[Event]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..events.len()).collect();
    idx.sort_by(|&a, &b| events[a].onset.cmp(&events[b].onset));
    idx
}

fn spanner_mark(m: &Mark) -> bool {
    matches!(m, Mark::Dynamic(_) | Mark::HairpinStart { .. } | Mark::HairpinEnd | Mark::TextSpan { .. })
}

/// The `\sustainOn` that holds the pedal down when measure `first` begins, as (measure,
/// measure voice, event, mark index); `None` when the pedal is up.
fn pedal_held_from(piece: &Piece, pv: usize, first: usize) -> Option<(usize, usize, usize, usize)> {
    for k in (0..first.min(piece.measures.len())).rev() {
        let Some(vi) = bar_of(piece, k, pv) else { continue };
        let events = &piece.measures[k].voices[vi].events;
        for &ei in time_order(events).iter().rev() {
            let e = &events[ei];
            // Within one event a release comes before a new depression.
            if let Some(mi) = e.marks.iter().position(|m| matches!(m, Mark::SustainOn)) {
                return Some((k, vi, ei, mi));
            }
            if e.marks.iter().any(|m| matches!(m, Mark::SustainOff)) {
                return None;
            }
        }
    }
    None
}

/// Left and right ink of a dynamic relative to the point it is centred on (as drawn by
/// [`Stage::dynamic_shapes`]).
fn dynamic_extent(font: &Font, s: &str) -> (f32, f32) {
    if let Some(code) = dynamic_glyph(s) {
        let b = font.bbox(code).unwrap_or_default();
        let oc = font.anchor(code, Anchor::OpticalCenter).map_or((b.x0 + b.x1) / 2.0, |p| p.0);
        return (b.x0 - oc, b.x1 - oc);
    }
    let width = dynamic_letters(font, s).1;
    (-width / 2.0, width / 2.0)
}

/// Horizontal rods that keep the dynamics and texts of a measure out of a staircase: `(a, b,
/// d)` asks the spacing to keep columns `a < b` of `cols` at least `d` apart (over the springs
/// between them), from the left item's right edge plus its lane's gap to the right item's
/// left edge, relative to their columns' x. Dynamics, hairpins and the expression text after
/// a dynamic belong exactly at their notes, so neighbours in that lane get a rod each and stay
/// in one row; a hairpin that starts at the left item, or on a spacer beside it after another
/// branch's dynamic there ([`prior_dynamic`]), adds its least length and gaps, so it is never
/// squeezed below a readable length. Texts get a rod to the
/// texts of the next note that has any in their lane: they stand in one row, at their notes, and
/// the bar widens for them ("pizz." and "arco" on neighbouring notes side by side, not a row
/// apart); part labels above a combined staff
/// count as texts there. These rods apply inside a measure; across a bar line [`joint_rods`]
/// keeps the same room. The finger changes between joined staves get theirs
/// too ([`change_rods`]).
pub fn lane_rods(piece: &Piece, k: usize, cols: &MeasureColumns, room: f32, font: &Font) -> Vec<(usize, usize, f32)> {
    // (staff, side, texts lane, column, left, right incl. its gap)
    let mut items: Vec<(usize, Dir, bool, usize, f32, f32)> =
        lane_extents(piece, k, cols, room, font).into_iter().map(|e| (e.staff, e.side, e.texts, e.column, e.left, e.right)).collect();
    items.sort_by(|a, b| (a.0, a.1 == Dir::Up, a.2, a.3).cmp(&(b.0, b.1 == Dir::Up, b.2, b.3)).then(a.4.total_cmp(&b.4)));
    let mut rods = Vec::new();
    for (i, p) in items.iter().enumerate() {
        // The next item of the lane; for a text, the first at a later note (texts of one note
        // stand above each other).
        let Some(q) = items[i + 1..].iter().find(|q| !p.2 || q.3 > p.3) else { continue };
        let same_lane = (q.0, q.1, q.2) == (p.0, p.1, p.2);
        let need = p.5 - q.4;
        if same_lane && p.3 < q.3 && need > 0.0 {
            rods.push((p.3, q.3, need));
        }
    }
    rods.extend(change_rods(piece, k, cols, font));
    rods
}

/// Room for the ornaments and fermatas of a measure ([`script_rods`]): between its columns, and
/// to the bar lines before and after it, as [`EdgeRods`] has them.
#[derive(Debug, Default, PartialEq)]
pub struct ScriptRods {
    pub between: Vec<(usize, usize, f32)>,
    pub starts: Vec<(usize, f32)>,
    pub ends: Vec<(Option<usize>, f32)>,
}

/// Horizontal rods that keep the ornaments and fermatas of neighbouring notes in one row: they
/// stand outside the staff, at one height over the notes within it; without the rods, where two
/// came nearer than [`SCRIPT_HPAD`] the later one would step out a row, and a run of them would
/// climb. Each such script, centred where
/// [`Stage::stack_from`] centres it (on the stem where the stem points to its side, else on the
/// main heads or the rest), keeps [`ORNAMENT_GAP`] from the next on its staff side in the
/// measure, and [`SCRIPT_BAR_PAD`] from the bar lines before and after the measure, so no bar
/// line strikes it through; the bar gives that room.
pub fn script_rods(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> ScriptRods {
    let mut out = ScriptRods::default();
    let items: Vec<(ScriptLane, (f32, f32))> = outside_scripts(piece, k, cols, font).into_iter().collect();
    let lane = |i: usize| items.get(i).map(|&((staff, up, _), _)| (staff, up));
    for (i, &((staff, up, ci), (left, right))) in items.iter().enumerate() {
        let first = i.checked_sub(1).and_then(lane) != Some((staff, up));
        if first && SCRIPT_BAR_PAD - left > 0.0 {
            out.starts.push((ci, SCRIPT_BAR_PAD - left));
        }
        match items.get(i + 1).filter(|_| lane(i + 1) == Some((staff, up))) {
            Some(&((_, _, cj), (next_left, _))) => {
                let need = right + ORNAMENT_GAP - next_left;
                if need > 0.0 {
                    out.between.push((ci, cj, need));
                }
            }
            None => out.ends.push((Some(ci), right + SCRIPT_BAR_PAD)),
        }
    }
    out
}

/// A staff side of a column: (staff, above, column).
type ScriptLane = (usize, bool, usize);

/// The ornaments and fermatas of measure `k` outside the staff: per staff side and column, how
/// far they reach left and right of the column, centred where [`Stage::stack_from`] centres
/// them (on the stem where the stem points to their side, else on the main heads or the rest).
fn outside_scripts(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> BTreeMap<ScriptLane, (f32, f32)> {
    let mut ext: BTreeMap<ScriptLane, (f32, f32)> = BTreeMap::new();
    let Some(m) = piece.measures.get(k) else { return ext };
    for (ci, c) in cols.columns.iter().enumerate() {
        for n in &c.notes {
            let Some(e) = m.voices.get(n.voice).and_then(|vm| vm.events.get(n.event)) else { continue };
            for mk in &e.marks {
                let Mark::Articulation { name, side } = mk else { continue };
                let Some(d) = script_def(name).filter(|d| d.rank >= RANK_ORNAMENT && d.fit == Fit::Outside) else { continue };
                let dir = script_side(n, d.home, *side);
                let Some(b) = font.bbox(if dir == Dir::Up { d.above } else { d.below }) else { continue };
                let half = (b.x1 - b.x0) * n.scale / 2.0;
                let cx = n.stem.filter(|s| s.dir == dir).map_or_else(|| change_column(n, font), |s| s.x);
                let x = ext.entry((n.staff, dir == Dir::Up, ci)).or_insert((f32::INFINITY, f32::NEG_INFINITY));
                *x = (x.0.min(cx - half), x.1.max(cx + half));
            }
        }
    }
    ext
}

/// Rods that keep a finger change in the gap of staves joined by bar lines clear of them
/// ([`Stage::clear_of_bars`]): its half width and [`FINGER_BAR_PAD`] on either side of its
/// column, the bar line before the measure standing at least [`BAR_NOTE_MIN`] before the first
/// column. A change on the first column moves right along the bar instead, so its rod to the
/// measure's end takes what the left needs beyond that. A staff that a brace or bracket joins on
/// the change's side counts, whether a system shows that neighbour or not.
fn change_rods(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> Vec<(usize, usize, f32)> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let end = cols.columns.len();
    let bbox = |c: u32| font.bbox(c);
    let mut rods = Vec::new();
    for (ci, c) in cols.columns.iter().enumerate() {
        for n in &c.notes {
            let Some(e) = m.voices.get(n.voice).and_then(|vm| vm.events.get(n.event)) else { continue };
            for side in [Dir::Up, Dir::Down] {
                let joined = piece.groups.iter().any(|g| {
                    matches!(g.kind, GroupKind::Brace | GroupKind::Bracket)
                        && match side {
                            Dir::Up => g.first < n.staff && n.staff <= g.last,
                            Dir::Down => g.first <= n.staff && n.staff < g.last,
                        }
                });
                if !joined {
                    continue;
                }
                let width = e
                    .marks
                    .iter()
                    .filter_map(|mk| match mk {
                        Mark::Fingering { fingers, side: s, .. } if fingers.len() > 1 && fingering_dir(piece, n, *s) == side => {
                            parts_box(bbox, &finger_parts(bbox, fingers, n.scale), n.scale)
                        }
                        _ => None,
                    })
                    .map(|b| b.x1 - b.x0)
                    .reduce(f32::max);
                let Some(width) = width else { continue };
                let dx = change_column(n, font);
                let half = width / 2.0 + FINGER_BAR_PAD;
                let left = half - dx;
                let mut right = half + dx;
                if ci == 0 {
                    right += (left - BAR_NOTE_MIN).max(0.0);
                } else if left > BAR_NOTE_MIN {
                    rods.push((0, ci, left - BAR_NOTE_MIN));
                }
                rods.push((ci, end, right));
            }
        }
    }
    rods
}

/// White between the ink before a breath mark or caesura and the sign, at least: it never
/// touches the note it follows (exact value: reason open).
const BREATH_BEFORE: f32 = 0.4;
/// White between a breath mark or caesura and the ink of the next column on its staff: the sign
/// marks the break just before that moment, so it stands by it, clear enough not to be read
/// as that note's accidental or articulation (exact value: reason open).
const BREATH_NEXT: f32 = 1.0;
/// White between a breath mark or caesura that ends its bar and the bar line (or a change before
/// it): more than before a note, so the sign does not join the line into one figure (exact
/// value: reason open).
const BREATH_BAR: f32 = 1.5;
/// Least white beside a breath mark or caesura at its height for a word above the staff (a
/// text, a tempo or rehearsal mark): more than the gap between two marks of one row (1 sp), so
/// the sign never joins a word as its punctuation (exact value: reason open).
const BREATH_WORD_GAP: f32 = 1.2;
/// How far the caesura reaches below the top staff line: it cuts through that line, as a
/// caesura is set [lit], and ends in the top space, clear of the second line.
const CAESURA_BELOW: f32 = 0.8;

/// A breath mark or caesura ([`Mark::Breath`]) of a measure: on event `event` of measure voice
/// `voice`, mark `mark`, on staff `staff`, standing at `at` (the end of the event).
#[derive(Debug, Clone, Copy)]
struct Breath {
    voice: usize,
    event: usize,
    mark: usize,
    kind: BreathKind,
    staff: usize,
    at: Frac,
}

fn breath_glyph(kind: BreathKind) -> u32 {
    match kind {
        BreathKind::Comma => smufl::BREATH_MARK_COMMA,
        BreathKind::Caesura => smufl::CAESURA,
    }
}

/// The breath marks and caesuras of measure `k`, in voice and event order.
fn breaths(piece: &Piece, k: usize) -> Vec<Breath> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let mut out = Vec::new();
    for (vi, vm) in m.voices.iter().enumerate() {
        for (ei, e) in vm.events.iter().enumerate() {
            let staff = piece.staff_of(vm.voice, e);
            for (mi, mk) in e.marks.iter().enumerate() {
                if let Mark::Breath(kind) = mk {
                    let Some(at) = e.onset.checked_add(e.dur) else { continue };
                    out.push(Breath { voice: vi, event: ei, mark: mi, kind: *kind, staff, at });
                }
            }
        }
    }
    out
}

/// The column a breath mark or caesura stands before: the first on its staff at or after its
/// moment (a grace column there included); `None` where none follows in the bar.
fn breath_next(cols: &MeasureColumns, b: &Breath) -> Option<usize> {
    cols.columns.iter().position(|c| c.onset >= b.at && c.extents.get(b.staff).is_some_and(|x| x.used))
}

/// Room for the breath marks and caesuras of a measure ([`Mark::Breath`]): between the last
/// column with ink on the sign's staff before it and the column it stands before,
/// [`BREATH_BEFORE`], the sign and [`BREATH_NEXT`]; for one that ends its bar, from that
/// column to the body end, [`BREATH_BEFORE`], the sign and [`BREATH_BAR`]. The ink before it
/// includes the ornaments and fermatas above that column ([`outside_scripts`]), which stand at
/// the sign's height. So the sign keeps its place before the next note at any force and never
/// touches the ink around it.
#[derive(Debug, Default, PartialEq)]
pub struct BreathRods {
    pub between: Vec<(usize, usize, f32)>,
    pub ends: Vec<(Option<usize>, f32)>,
}

pub fn breath_rods(piece: &Piece, k: usize, cols: &MeasureColumns, font: &Font) -> BreathRods {
    let mut rods = BreathRods::default();
    let list = breaths(piece, k);
    let scripts = if list.is_empty() { BTreeMap::new() } else { outside_scripts(piece, k, cols, font) };
    for b in list {
        let width = font.bbox(breath_glyph(b.kind)).map_or(0.0, |r| r.x1 - r.x0);
        let used = |c: &super::columns::Column| c.extents.get(b.staff).is_some_and(|x| x.used);
        let next = breath_next(cols, &b);
        let before = cols.columns[..next.unwrap_or(cols.columns.len())].iter().rposition(used);
        // The ink before it: the column's, or an ornament or fermata above it reaching further
        // right at the sign's height (a fermata is wider than its head).
        let right = before.map_or(0.0, |p| {
            let above = scripts.get(&(b.staff, true, p)).map_or(f32::NEG_INFINITY, |x| x.1);
            cols.columns[p].extents[b.staff].right.max(above)
        });
        match (before, next) {
            (Some(p), Some(n)) => {
                let need = right + BREATH_BEFORE + width + BREATH_NEXT - cols.columns[n].extents[b.staff].left;
                rods.between.push((p, n, need));
            }
            // The event before it has a column on its staff, so a sign before a column always
            // has one before it.
            (None, Some(_)) => {}
            (_, None) => rods.ends.push((before, right + BREATH_BEFORE + width + BREATH_BAR)),
        }
    }
    rods
}

/// Whether bar lines run through the gap on `side` of `staff`: a brace or bracket joins it to
/// a printed staff there (as for [`change_rods`], whether a system shows that staff or not).
fn faces_joined(piece: &Piece, staff: usize, side: Dir) -> bool {
    let printed = |s: usize| piece.staves.get(s).is_some_and(|st| st.merged_into.is_none());
    piece.groups.iter().any(|g| {
        matches!(g.kind, GroupKind::Brace | GroupKind::Bracket)
            && match side {
                Dir::Up => g.first < staff && staff <= g.last && (g.first..staff).any(printed),
                Dir::Down => g.first <= staff && staff < g.last && (staff + 1..=g.last).any(printed),
            }
    })
}

/// Left edge, centre of the main heads (or of the rest) and right edge of a note of a column,
/// relative to the column, as [`Stage::geom`] has them.
fn note_span(n: &NoteLayout, font: &Font) -> Option<(f32, f32, f32)> {
    if n.heads.is_empty() {
        let rest = n.rest?;
        let b = font.bbox(rest.glyph).unwrap_or_default();
        return Some((rest.x + b.x0, rest.x + (b.x0 + b.x1) / 2.0, rest.x + b.x1));
    }
    let l = n.heads.iter().map(|h| h.x).fold(f32::INFINITY, f32::min);
    let r = n.heads.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max);
    Some((l, change_column(n, font), r))
}

/// Where the dynamics and spanners of event `ei` of measure voice `vi` stand, for the spacing,
/// as [`Stage::dyn_geom`] places them: the column they hang from (`None`: the body start, in a
/// measure with no column at the event's onset), and their note's left edge, centre and right
/// edge relative to it. `None` for an event between columns.
fn dyn_anchor(piece: &Piece, k: usize, cols: &MeasureColumns, vi: usize, ei: usize, font: &Font) -> Option<(Option<usize>, f32, f32, f32)> {
    let vm = piece.measures.get(k)?.voices.get(vi)?;
    let e = vm.events.get(ei)?;
    let own = cols.columns.iter().enumerate().find_map(|(ci, c)| c.notes.iter().find(|n| n.voice == vi && n.event == ei).map(|n| (ci, n)));
    if let Some((ci, n)) = own {
        if let Some((l, cx, r)) = note_span(n, font) {
            return Some((Some(ci), l, cx, r));
        }
    }
    let at = cols.columns.iter().position(|c| c.grace == 0 && c.onset == e.onset);
    if matches!(e.kind, EventKind::MeasureRest) {
        let staff = piece.voices.get(vm.voice).map_or(0, |v| v.staff);
        let w = font.bbox(smufl::NOTEHEAD_BLACK).map_or(1.18, |b| b.x1 - b.x0);
        let Some(ci) = at else { return e.onset.is_zero().then_some((None, 0.0, w / 2.0, w)) };
        let on_staff: Vec<&NoteLayout> = cols.columns[ci].notes.iter().filter(|n| n.staff == staff).collect();
        let (l, cx, r) = on_staff.iter().find(|n| !n.heads.is_empty()).or(on_staff.first()).and_then(|n| note_span(n, font)).unwrap_or((0.0, w / 2.0, w));
        return Some((Some(ci), l, cx, r));
    }
    at.map(|ci| (Some(ci), 0.0, 0.59, 1.18))
}

/// The event whose dynamic a hairpin starting on spacer `ei` of measure voice `vi` follows in
/// its row: for a spacer with no dynamic of its own, the last event of its stream in the measure
/// (any `<< \\ >>` branch) at its moment or before that has a dynamic and starts no spanner
/// (one that does is followed by its own spanner, whose joint rules apply); `None` otherwise.
/// The hairpin starts [`HAIRPIN_GAP`] after that dynamic, so the two keep one row
/// ([`Stage::spread_spacers`], [`spacer_rods`], [`Stage::dynamics_and_texts`]).
fn prior_dynamic(piece: &Piece, k: usize, vi: usize, ei: usize) -> Option<usize> {
    let events = &piece.measures.get(k)?.voices.get(vi)?.events;
    let e = events.get(ei)?;
    let dynamic = |e: &Event| e.marks.iter().any(|m| matches!(m, Mark::Dynamic(_)));
    if e.kind != EventKind::Spacer || e.grace.is_some() || dynamic(e) {
        return None;
    }
    let (i, d) = events
        .iter()
        .enumerate()
        .filter(|&(i, d)| i != ei && d.grace.is_none() && d.onset <= e.onset && (dynamic(d) || d.marks.iter().any(|m| span_of(m).is_some())))
        .max_by_key(|&(i, d)| (d.onset, i))?;
    (dynamic(d) && !d.marks.iter().any(|m| span_of(m).is_some())).then_some(i)
}

/// Left and right ink of the dynamics of an event around the centre `cx` they stand on (the
/// first centred, the others after it, [`Stage::dynamics_and_texts`]); `None` without one.
fn dynamics_ink(e: &Event, cx: f32, font: &Font) -> Option<(f32, f32)> {
    let mut here: Option<(f32, f32)> = None;
    for mk in &e.marks {
        if let Mark::Dynamic(s) = mk {
            let (a, b) = dynamic_extent(font, s);
            here = Some(match here {
                None => (cx + a, cx + b),
                Some((l, r)) => (l, r + ONE_NOTE_GAP + (b - a)),
            });
        }
    }
    here
}

/// Room the dynamics and hairpins of a measure need towards its edges ([`edge_rods`]).
#[derive(Debug, Default, PartialEq)]
pub struct EdgeRods {
    /// (column, least distance from the body start to it): a dynamic clear of the bar line
    /// before the measure. Not needed where the measure starts a line.
    pub starts: Vec<(usize, f32)>,
    /// (column or `None` for the body start, least distance from there to the body end): a
    /// dynamic clear of the bar line after the measure.
    pub ends: Vec<(Option<usize>, f32)>,
    /// The same for a hairpin that ends with the measure.
    pub tails: Vec<(Option<usize>, f32)>,
}

/// Rods to the edges of measure `k`, which [`lane_rods`] (between columns) cannot ask for.
///
/// A dynamic in a gap that bar lines run through ([`faces_joined`]) keeps [`DYNAMIC_BAR_PAD`]
/// from the bar lines before and after its measure, so none strikes it through: the measure
/// gives the room and the dynamic stays centred on its note (moving the dynamic right
/// instead would take it off its note). The dynamic of a whole-bar rest in a
/// measure without columns stands after the bar line ([`Stage::dynamics_and_texts`]) and gets
/// its width.
///
/// A hairpin from the measure's last marked event to the first event of the next measure (or
/// one that nothing ends) gets its least length before the bar line, where it ends
/// ([`Stage::dynamics_and_texts`]), after the dynamics of its event (on a spacer, those of the
/// event before it in its stream at that column), and what the dynamic it ends on reaches left
/// of that bar line: `starting` are the spanners that start in the measure ([`spanners`]),
/// `next` the next measure's columns.
pub fn edge_rods(piece: &Piece, k: usize, cols: &MeasureColumns, next: Option<&MeasureColumns>, starting: &[Spanner], font: &Font) -> EdgeRods {
    let mut out = EdgeRods::default();
    let Some(m) = piece.measures.get(k) else { return out };
    let lane = |voice: usize, k: usize| -> Option<(usize, Dir)> {
        let v = piece.voices.get(voice).filter(|v| !v.pedal)?;
        Some((v.staff.min(piece.staves.len().saturating_sub(1)), dynamics_side(piece, voice, k)))
    };
    for (vi, vm) in m.voices.iter().enumerate() {
        let Some((staff, side)) = lane(vm.voice, k) else { continue };
        if !faces_joined(piece, staff, side) {
            continue;
        }
        for (ei, e) in vm.events.iter().enumerate() {
            if !e.marks.iter().any(|mk| matches!(mk, Mark::Dynamic(_))) {
                continue;
            }
            let Some((col, _, cx, _)) = dyn_anchor(piece, k, cols, vi, ei, font) else { continue };
            let Some((l, r)) = dynamics_ink(e, cx, font) else { continue };
            match col {
                Some(ci) => {
                    if DYNAMIC_BAR_PAD - l > 0.0 {
                        out.starts.push((ci, DYNAMIC_BAR_PAD - l));
                    }
                    out.ends.push((Some(ci), r + DYNAMIC_BAR_PAD));
                }
                None => out.ends.push((None, r - l + 2.0 * DYNAMIC_BAR_PAD)),
            }
        }
    }
    for sp in starting.iter().filter(|sp| sp.start.0 == k && matches!(sp.span, Span::Hairpin { .. })) {
        let (_, vi, ei, _) = sp.start;
        let Some(e) = m.voices.get(vi).and_then(|vm| vm.events.get(ei)) else { continue };
        let Some(reach) = end_reach(piece, k, next, sp.end, font) else { continue };
        let Some((col, left, cx, _)) = dyn_anchor(piece, k, cols, vi, ei, font) else { continue };
        // On a spacer at the column of the dynamic before it in its stream (another branch's),
        // it starts after that dynamic ([`prior_dynamic`]).
        let ink = dynamics_ink(e, cx, font).or_else(|| {
            let di = prior_dynamic(piece, k, vi, ei)?;
            let (pcol, _, pcx, _) = dyn_anchor(piece, k, cols, vi, di, font)?;
            (pcol == col).then(|| dynamics_ink(m.voices.get(vi)?.events.get(di)?, pcx, font)).flatten()
        });
        // A dynamic at the body start stands after the bar line where bar lines run through.
        let after_bar = col.is_none() && m.voices.get(vi).and_then(|vm| lane(vm.voice, k)).is_some_and(|(staff, side)| faces_joined(piece, staff, side));
        let x0 = match ink {
            Some((l, r)) if after_bar => r + (DYNAMIC_BAR_PAD - l).max(0.0) + HAIRPIN_GAP,
            Some((_, r)) => r + HAIRPIN_GAP,
            None => left,
        };
        out.tails.push((col, x0 + HAIRPIN_MIN_LEN + HAIRPIN_GAP + reach));
    }
    out
}

/// For a hairpin of measure `k` that stops before its bar line (`end` the event that ends it,
/// `next` the next measure's columns): how far the dynamic at its end reaches left of the bar
/// line's right edge (0 for none, or where nothing ends it); `None` when it ends elsewhere than
/// at the next measure's first moment and so runs past the bar line.
fn end_reach(piece: &Piece, k: usize, next: Option<&MeasureColumns>, end: Option<(usize, usize, usize)>, font: &Font) -> Option<f32> {
    let Some((k2, vj, ej)) = end else { return Some(0.0) };
    if k2 != k + 1 {
        return None;
    }
    let vm = piece.measures.get(k2)?.voices.get(vj)?;
    let t = vm.events.get(ej)?;
    if !t.onset.is_zero() {
        return None;
    }
    let joined = piece.voices.get(vm.voice).filter(|v| !v.pedal).is_some_and(|v| {
        faces_joined(piece, v.staff.min(piece.staves.len().saturating_sub(1)), dynamics_side(piece, vm.voice, k2))
    });
    let bar = bar_width(piece.measures.get(k)?.bar_end, font);
    let anchor = next.and_then(|nc| dyn_anchor(piece, k2, nc, vj, ej, font));
    Some(match anchor.and_then(|(col, _, cx, _)| dynamics_ink(t, cx, font).map(|(l, _)| (col, l))) {
        Some(_) if joined => 0.0,
        Some((Some(_), l)) => (-(bar + BAR_NOTE_MIN + l)).max(0.0),
        Some((None, l)) => (-(bar + l)).max(0.0),
        None => 0.0,
    })
}

/// Rods for the hairpins on spacers of a measure ([`spacer_rods`]): between columns, from the
/// body start to a column, and from a column (`None`: the body start) to the body end.
#[derive(Debug, Default, PartialEq)]
pub struct SpacerRods {
    pub between: Vec<(usize, usize, f32)>,
    pub starts: Vec<(usize, f32)>,
    pub ends: Vec<(Option<usize>, f32)>,
}

/// Room for the hairpins on spacers that stand between columns (a swell on short spacers under
/// a held note), which no other rod gives: such a spacer has no column, and
/// [`Stage::spread_spacers`] moves it within the room the columns around it leave. Each spacer
/// that starts or ends a hairpin keeps its box, or its dynamics, between the columns around it;
/// a hairpin of the measure from a column or another such spacer of its stream and branch to
/// it, or from it to a column, to the next such spacer or to the bar line (ended at the next
/// measure's first moment, or by nothing), keeps its least length and the gaps at its ends; a
/// `\!` alone on the measure's last spacer ends its hairpin before the bar line; a hairpin
/// starts [`HAIRPIN_GAP`] after the dynamic before it in its stream ([`prior_dynamic`]). So the
/// hairpins of a swell keep their row and their bar, and its end dynamic its row.
/// `spanners` are the piece's ([`spanners`]), `next` the next measure's columns.
pub fn spacer_rods(piece: &Piece, k: usize, cols: &MeasureColumns, next: Option<&MeasureColumns>, spanners: &[Spanner], font: &Font) -> SpacerRods {
    /// A spacer that starts or ends a hairpin; x relative to the columns, `None` for the body
    /// start in `lows` and for the body end in `highs`.
    struct Node {
        at: (usize, usize),
        /// Measure voice and branch.
        group: (usize, u8),
        /// Where a hairpin starting at it starts and where one ending at it ends, from its x.
        starts: f32,
        ends: f32,
        /// Its x at least this far after a column, and at least this far before one.
        lows: Vec<(Option<usize>, f32)>,
        highs: Vec<(Option<usize>, f32)>,
    }
    let mut out = SpacerRods::default();
    let Some(m) = piece.measures.get(k) else { return out };
    let column_at = |onset: Frac| cols.columns.iter().position(|c| c.grace == 0 && c.onset == onset);
    let event = |vi: usize, ei: usize| m.voices.get(vi).and_then(|vm| vm.events.get(ei));
    let floating = |e: &Event| e.kind == EventKind::Spacer && e.grace.is_none() && column_at(e.onset).is_none();
    let ends_span = |mk: &Mark| span_of(mk).is_some() || matches!(mk, Mark::HairpinEnd | Mark::Dynamic(_));
    if !m.voices.iter().any(|vm| vm.events.iter().any(|e| floating(e) && e.marks.iter().any(ends_span))) {
        return out;
    }
    let pins: Vec<&Spanner> = spanners
        .iter()
        .filter(|sp| matches!(sp.span, Span::Hairpin { .. }) && (sp.start.0 == k || sp.end.is_some_and(|t| t.0 == k)))
        .collect();
    // As [`Stage::dyn_geom`] places an event of a column: its own note, else the note of its
    // staff there (a head first).
    let anchor = |vi: usize, ei: usize| -> Option<(Option<usize>, f32, f32, f32)> {
        let e = event(vi, ei)?;
        if e.kind == EventKind::Spacer {
            let ci = column_at(e.onset)?;
            let staff = piece.voices.get(m.voices[vi].voice).map_or(0, |v| v.staff);
            let on_staff: Vec<&NoteLayout> = cols.columns[ci].notes.iter().filter(|n| n.staff == staff).collect();
            if let Some((l, cx, r)) = on_staff.iter().find(|n| !n.heads.is_empty()).or(on_staff.first()).and_then(|n| note_span(n, font)) {
                return Some((Some(ci), l, cx, r));
            }
        }
        dyn_anchor(piece, k, cols, vi, ei, font)
    };
    // As [`Stage::spread_spacers`] places a hairpin's ends at an event whose dynamics stand on
    // `cx`, with its left and right edges `l`, `r`.
    let starts_at = |e: &Event, l: f32, cx: f32| dynamics_ink(e, cx, font).map_or(l, |(_, r)| r + HAIRPIN_GAP);
    let ends_at = |e: &Event, l: f32, cx: f32, r: f32| match dynamics_ink(e, cx, font) {
        Some((dl, _)) => dl - HAIRPIN_GAP,
        None if e.marks.contains(&Mark::HairpinEnd) && !e.marks.iter().any(|mk| span_of(mk).is_some()) => r,
        None => l - HAIRPIN_GAP,
    };
    let g = spacer_geom(0.0, None);
    let node_at = |vi: usize, ei: usize| -> Option<Node> {
        let e = event(vi, ei).filter(|e| floating(e))?;
        // The columns around it.
        let t = frac_f64(e.onset);
        let (mut prev, mut next_col) = (None, None);
        for (ci, c) in cols.columns.iter().enumerate().filter(|(_, c)| c.grace == 0) {
            if c.time < t {
                prev = Some(ci);
            } else {
                next_col = Some(ci);
                break;
            }
        }
        let ends = ends_at(e, g.left, g.cx, g.right);
        let (lo, hi) = match dynamics_ink(e, g.cx, font) {
            Some((l, r)) => (g.right - l, r),
            None => (0.0, g.right),
        };
        let mut highs = vec![(next_col, hi)];
        if ends > 0.0 && next_col.is_none() {
            highs.push((None, HAIRPIN_GAP + ends));
        }
        Some(Node { at: (vi, ei), group: (vi, e.sub), starts: starts_at(e, g.left, g.cx), ends, lows: vec![(prev, lo)], highs })
    };
    let mut nodes: Vec<Node> = Vec::new();
    for sp in &pins {
        let ats = [(sp.start.0 == k).then_some((sp.start.1, sp.start.2)), sp.end.filter(|t| t.0 == k).map(|t| (t.1, t.2))];
        for (vi, ei) in ats.into_iter().flatten() {
            if !nodes.iter().any(|n| n.at == (vi, ei)) {
                nodes.extend(node_at(vi, ei));
            }
        }
    }
    if nodes.is_empty() {
        return out;
    }
    // Links (from, to, least distance between their x): a hairpin between two spacers of one
    // group, and the gap after the dynamic before a start spacer ([`prior_dynamic`]).
    let mut links: Vec<(usize, usize, f32)> = Vec::new();
    // The right edge of the dynamics of event `ei` of measure voice `vi` at a column: that
    // column and the edge relative to it.
    let ink_at = |vi: usize, ei: usize| -> Option<(Option<usize>, f32)> {
        let (col, _, cx, _) = anchor(vi, ei)?;
        Some((col, dynamics_ink(event(vi, ei)?, cx, font)?.1))
    };
    for a in 0..nodes.len() {
        let (vi, ei) = nodes[a].at;
        if !pins.iter().any(|sp| sp.start.0 == k && (sp.start.1, sp.start.2) == (vi, ei)) {
            continue;
        }
        let Some(di) = prior_dynamic(piece, k, vi, ei) else { continue };
        let Some(d) = event(vi, di) else { continue };
        if !floating(d) {
            if let Some((col, r)) = ink_at(vi, di) {
                let x = r + HAIRPIN_GAP - nodes[a].starts;
                nodes[a].lows.push((col, x));
            }
        } else if d.sub == nodes[a].group.1 {
            let i = match nodes.iter().position(|n| n.at == (vi, di)) {
                Some(i) => i,
                None => {
                    let Some(n) = node_at(vi, di) else { continue };
                    nodes.push(n);
                    nodes.len() - 1
                }
            };
            let r = dynamics_ink(d, g.cx, font).map_or(0.0, |x| x.1);
            links.push((i, a, r + HAIRPIN_GAP - nodes[a].starts));
        }
    }
    for sp in &pins {
        let a = (sp.start.0 == k).then(|| nodes.iter().position(|n| n.at == (sp.start.1, sp.start.2))).flatten();
        let b = sp.end.filter(|t| t.0 == k).and_then(|t| nodes.iter().position(|n| n.at == (t.1, t.2)));
        match (a, b) {
            (Some(a), Some(b)) if nodes[a].group == nodes[b].group => {
                links.push((a, b, HAIRPIN_MIN_LEN + nodes[a].starts - nodes[b].ends));
                continue;
            }
            (Some(_), Some(_)) | (None, None) => continue,
            _ => {}
        }
        if let Some(b) = b {
            // From a column of the measure, and after the dynamic before its start there.
            let from = (sp.start.0 == k).then(|| event(sp.start.1, sp.start.2).zip(anchor(sp.start.1, sp.start.2))).flatten();
            if let Some((e, (col, l, cx, _))) = from {
                let x = starts_at(e, l, cx) + HAIRPIN_MIN_LEN - nodes[b].ends;
                nodes[b].lows.push((col, x));
                let prior = prior_dynamic(piece, k, sp.start.1, sp.start.2).filter(|&di| event(sp.start.1, di).is_some_and(|d| !floating(d)));
                if let Some((col, r)) = prior.and_then(|di| ink_at(sp.start.1, di)) {
                    let x = r + HAIRPIN_GAP + HAIRPIN_MIN_LEN - nodes[b].ends;
                    nodes[b].lows.push((col, x));
                }
            }
        }
        if let Some(a) = a {
            let need = HAIRPIN_MIN_LEN + nodes[a].starts;
            match sp.end {
                // To a column of the measure.
                Some((k2, vj, ej)) if k2 == k => {
                    if let Some((e, (Some(col), l, cx, r))) = event(vj, ej).zip(anchor(vj, ej)) {
                        nodes[a].highs.push((Some(col), need - ends_at(e, l, cx, r)));
                    }
                }
                // To the bar line, or before the next measure's first dynamic.
                end => {
                    if let Some(reach) = end_reach(piece, k, next, end, font) {
                        nodes[a].highs.push((None, need + HAIRPIN_GAP + reach));
                    }
                }
            }
        }
    }
    // Each least distance after a node's lower bound, along the hairpins from it, to an upper
    // bound of a node on the way: the room between those two columns (in their order, so the
    // spacing applies them alike every time).
    let mut rods: BTreeMap<(Option<usize>, Option<usize>), f32> = BTreeMap::new();
    for a in 0..nodes.len() {
        let (mut j, mut along) = (a, 0.0);
        for _ in 0..nodes.len() {
            for &(from, lo) in &nodes[a].lows {
                for &(to, hi) in &nodes[j].highs {
                    let d = rods.entry((from, to)).or_insert(0.0);
                    *d = d.max(lo + along + hi);
                }
            }
            let Some(&(_, b, d)) = links.iter().find(|l| l.0 == j) else { break };
            along += d;
            j = b;
        }
    }
    for ((from, to), d) in rods.into_iter().filter(|r| r.1 > 0.0) {
        match (from, to) {
            (Some(a), Some(b)) if a < b => out.between.push((a, b, d)),
            (Some(_), Some(_)) => {}
            (None, Some(b)) => out.starts.push((b, d)),
            (a, None) => out.ends.push((a, d)),
        }
    }
    out
}

/// x of a finger change's column relative to its note's column: the centre of the main heads
/// ([`Stage::head_column`]), or of the rest.
fn change_column(n: &NoteLayout, font: &Font) -> f32 {
    if n.heads.is_empty() {
        return n.rest.map_or(0.0, |r| {
            let b = font.bbox(r.glyph).unwrap_or_default();
            r.x + (b.x0 + b.x1) / 2.0 * n.scale
        });
    }
    let main: Vec<_> = n.heads.iter().filter(|h| !h.displaced).collect();
    let main = if main.is_empty() { n.heads.iter().collect() } else { main };
    let l = main.iter().map(|h| h.x).fold(f32::INFINITY, f32::min);
    let r = main.iter().map(|h| h.x + h.width).fold(f32::NEG_INFINITY, f32::max);
    (l + r) / 2.0
}

/// A row item of dynamics or texts at a note, relative to its column's x ([`lane_extents`]).
struct LaneExtent {
    staff: usize,
    side: Dir,
    /// In a texts lane (else the dynamics lane).
    texts: bool,
    column: usize,
    left: f32,
    /// Right edge of its ink, and with the room it keeps after it.
    ink: f32,
    right: f32,
}

/// The items of the rows of dynamics and texts of measure `k` as [`lane_rods`] sees them: those
/// of the notes of its columns, and those of a spacer at a column, which stand from the
/// column's x as a black head's would ([`spacer_geom`]). `room`: as for [`line_end_reach`].
fn lane_extents(piece: &Piece, k: usize, cols: &MeasureColumns, room: f32, font: &Font) -> Vec<LaneExtent> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    // (column, measure voice, event, left, centre of the dynamics)
    let mut at: Vec<(usize, usize, usize, f32, f32)> = Vec::new();
    for (ci, c) in cols.columns.iter().enumerate() {
        for n in &c.notes {
            let (left, cx) = note_centre(n);
            at.push((ci, n.voice, n.event, left, cx));
        }
    }
    for (vi, vm) in m.voices.iter().enumerate() {
        for (ei, _) in vm.events.iter().enumerate().filter(|(_, e)| e.kind == EventKind::Spacer && e.grace.is_none()) {
            if let Some(ci) = cols.columns.iter().position(|c| c.grace == 0 && c.onset == vm.events[ei].onset) {
                let g = spacer_geom(0.0, None);
                at.push((ci, vi, ei, g.left, g.cx));
            }
        }
    }
    let mut items: Vec<LaneExtent> = Vec::new();
    for (ci, voice, event, left, cx) in at {
        // A hairpin on a spacer at the column of the dynamic before it in its stream (another
        // branch's) starts after that dynamic ([`prior_dynamic`]): its least length counts
        // from there.
        let prior = prior_dynamic(piece, k, voice, event)
            .and_then(|di| {
                let (pcol, _, pcx, _) = dyn_anchor(piece, k, cols, voice, di, font)?;
                (pcol == Some(ci)).then(|| dynamics_ink(m.voices.get(voice)?.events.get(di)?, pcx, font)).flatten()
            })
            .map(|(_, r)| r);
        for x in event_extents(piece, k, voice, event, left, cx, prior, room, font) {
            items.push(LaneExtent { staff: lane_staff(piece, k, voice, event, x.texts), side: x.side, texts: x.texts, column: ci, left: x.left, ink: x.ink, right: x.right });
        }
    }
    items
}

/// The staff of the row an event's texts (`texts`) or dynamics stand in: texts stand with their
/// note, on the other staff after a `\change Staff`; dynamics keep to the staff of their hand.
fn lane_staff(piece: &Piece, k: usize, voice: usize, event: usize, texts: bool) -> usize {
    let staff = piece.measures.get(k).and_then(|m| m.voices.get(voice)).map_or(0, |vm| {
        let own = piece.voices.get(vm.voice).map_or(0, |v| v.staff);
        vm.events.get(event).filter(|_| texts).map_or(own, |e| piece.staff_of(vm.voice, e))
    });
    staff.min(piece.staves.len().saturating_sub(1))
}

/// A row item of one event ([`event_extents`]), relative to where its note stands.
struct EventExtent {
    side: Dir,
    texts: bool,
    /// Hangs from the note's own place, as texts do, not from its dynamics' ([`Stage::dyn_geom`]).
    text_first: bool,
    left: f32,
    ink: f32,
    right: f32,
}

/// The row items of event `event` of measure voice `voice`: its dynamics with what follows them
/// in their row, its texts and its part label. `left` is the left edge of its note, `cx` the
/// centre its dynamics stand on, `prior` the right edge of the dynamic a hairpin starting here
/// follows ([`prior_dynamic`]). The word of a spelled-out crescendo keeps the row's gap after it,
/// so the dynamic it leads to, or the next word, stands beside it in the row.
#[allow(clippy::too_many_arguments)]
fn event_extents(piece: &Piece, k: usize, voice: usize, event: usize, left: f32, cx: f32, prior: Option<f32>, room: f32, font: &Font) -> Vec<EventExtent> {
    let mut items = Vec::new();
    let Some(vm) = piece.measures.get(k).and_then(|m| m.voices.get(voice)) else { return items };
    let Some(e) = vm.events.get(event) else { return items };
    if piece.voices.get(vm.voice).is_some_and(|v| v.pedal) {
        return items;
    }
    let dside = dynamics_side(piece, vm.voice, k);
    // The dynamics lane at this note: (left, right) so far.
    let mut here = dynamics_ink(e, cx, font);
    let text_first = here.is_none();
    for mk in &e.marks {
        let Mark::Text { runs, side } = mk else { continue };
        let tside = if *side == Side::Below { Dir::Down } else { Dir::Up };
        let w = wrapped_width(runs, TEXT_SIZE, room);
        if tside == dside && (expression(runs) || tside == Dir::Down) {
            here = Some(match here {
                None => (left, left + w),
                Some((l, r)) => (l, r + 0.5 + w),
            });
        } else {
            items.push(EventExtent { side: tside, texts: true, text_first: true, left, ink: left + w, right: left + w + TEXT_GAP });
        }
    }
    if let Some(label) = e.part_label {
        let w = text_width_em(part_label_text(label), TextStyle::Bold) * TEXT_SIZE;
        items.push(EventExtent { side: Dir::Up, texts: true, text_first: true, left, ink: left + w, right: left + w + TEXT_GAP });
    }
    let starts = e.marks.iter().any(|mk| span_of(mk).is_some());
    let word = span_word_width(e);
    if let Some((l, r)) = here {
        let (ink, right) = match word {
            Some(w) => (r + HAIRPIN_GAP + w, r + HAIRPIN_GAP + w + DYNAMICS.gap),
            None if starts => (r, r + 2.0 * HAIRPIN_GAP + HAIRPIN_MIN_LEN),
            None => (r, r + DYNAMICS.gap),
        };
        items.push(EventExtent { side: dside, texts: false, text_first, left: l, ink, right });
    } else if let Some(w) = word {
        items.push(EventExtent { side: dside, texts: false, text_first: false, left, ink: left + w, right: left + w + DYNAMICS.gap });
    } else if starts {
        let from = prior.map_or(left, |r| left.max(r + HAIRPIN_GAP));
        items.push(EventExtent { side: dside, texts: false, text_first: false, left: from, ink: left, right: from + HAIRPIN_MIN_LEN + HAIRPIN_GAP });
    }
    items
}

/// Where a row item of a measure hangs from ([`row_items`]).
#[derive(Debug, Clone, Copy, PartialEq)]
enum RowAnchor {
    Column(usize),
    /// The body start.
    Start,
    /// The middle of the body (the texts of a whole-bar rest).
    Middle,
    /// Between two columns (`None`: the body's start, or its end), at this share of the way: a
    /// spacer without a column ([`Stage::x_at`]).
    Between(Option<usize>, Option<usize>, f32),
}

impl RowAnchor {
    /// Its x, given the measure's column positions with the body end last.
    fn x(self, pos: &[f32]) -> f32 {
        let end = pos.last().copied().unwrap_or(0.0);
        let at = |c: usize| pos.get(c).copied().unwrap_or(end);
        match self {
            RowAnchor::Column(c) => at(c),
            RowAnchor::Start => 0.0,
            RowAnchor::Middle => end / 2.0,
            RowAnchor::Between(a, b, share) => {
                let (a, b) = (a.map_or(0.0, at), b.map_or(end, at));
                a + (b - a) * share
            }
        }
    }
}

/// An item of a row of dynamics or texts, for the room it keeps across a bar line
/// ([`joint_rods`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowItem {
    /// Staff, side and whether it stands in the texts lane.
    lane: (usize, Dir, bool),
    from: RowAnchor,
    left: f32,
    /// Right edge with the gap it keeps after it.
    right: f32,
}

/// Every row item of measure `k`: those at its columns ([`lane_extents`]), those of its
/// whole-bar rests, and those of spacers between its columns. Not those of a spacer between
/// columns that starts or ends a hairpin (`spanners`): it moves within its bar, which keeps its
/// room ([`spacer_rods`]).
pub fn row_items(piece: &Piece, k: usize, cols: &MeasureColumns, spanners: &[Spanner], room: f32, font: &Font) -> Vec<RowItem> {
    let Some(m) = piece.measures.get(k) else { return Vec::new() };
    let mut out: Vec<RowItem> = lane_extents(piece, k, cols, room, font)
        .into_iter()
        .map(|x| RowItem { lane: (x.staff, x.side, x.texts), from: RowAnchor::Column(x.column), left: x.left, right: x.right })
        .collect();
    let staff_of = |vi: usize| piece.voices.get(m.voices[vi].voice).map_or(0, |v| v.staff).min(piece.staves.len().saturating_sub(1));
    for (vi, vm) in m.voices.iter().enumerate() {
        for (ei, e) in vm.events.iter().enumerate().filter(|(_, e)| e.grace.is_none() && !e.marks.is_empty()) {
            let staff = staff_of(vi);
            if e.kind == EventKind::MeasureRest {
                let Some((col, l, cx, _)) = dyn_anchor(piece, k, cols, vi, ei, font) else { continue };
                for x in event_extents(piece, k, vi, ei, l, cx, None, room, font) {
                    // With no column, its dynamics stand clear of the bar line that runs through
                    // their gap.
                    let clear = if col.is_none() && faces_joined(piece, staff, x.side) { (DYNAMIC_BAR_PAD - x.left).max(0.0) } else { 0.0 };
                    // Its texts stand over the centred rest ([`Stage::geom`]), 0.75 left of it.
                    let (from, dx) =
                        if x.text_first { (RowAnchor::Middle, -0.75 - l) } else { (col.map_or(RowAnchor::Start, RowAnchor::Column), clear) };
                    out.push(RowItem { lane: (staff, x.side, x.texts), from, left: x.left + dx, right: x.right + dx });
                }
            } else if e.kind == EventKind::Spacer && !cols.columns.iter().any(|c| c.grace == 0 && c.onset == e.onset) {
                let pinned = |sp: &Spanner| (sp.start.0, sp.start.1, sp.start.2) == (k, vi, ei) || sp.end == Some((k, vi, ei));
                if spanners.iter().any(|sp| matches!(sp.span, Span::Hairpin { .. }) && pinned(sp)) {
                    continue;
                }
                let t = frac_f64(e.onset);
                let (mut a, mut b) = ((None, 0.0), (None, cols.length));
                for (ci, c) in cols.columns.iter().enumerate().filter(|(_, c)| c.grace == 0) {
                    if c.time <= t {
                        a = (Some(ci), c.time);
                    } else {
                        b = (Some(ci), c.time);
                        break;
                    }
                }
                if b.1 <= a.1 {
                    continue;
                }
                let g = spacer_geom(0.0, None);
                let from = RowAnchor::Between(a.0, b.0, ((t - a.1) / (b.1 - a.1)) as f32);
                for x in event_extents(piece, k, vi, ei, g.left, g.cx, None, room, font) {
                    out.push(RowItem { lane: (lane_staff(piece, k, vi, ei, x.texts), x.side, x.texts), from, left: x.left, right: x.right });
                }
            }
        }
    }
    out
}

/// A rod to the end of a measure's body that depends on the force: from a column (`None`: the
/// body start), its least distance, and the one at natural width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointRod {
    pub from: Option<usize>,
    pub least: f32,
    pub natural: f32,
}

/// Room at the end of measure `k` that keeps its last dynamics and texts in one row with the
/// first ones of the measures after it, as [`lane_rods`] does inside a measure: from the right
/// edge of the item, its gap included, to the left edge of the next item of its lane, over the
/// bar lines and changes between them (`gaps[j]`: bar line `j` and the changes after it). The
/// room goes to the end of measure `k`, after the item's own note. `items` are every measure's
/// row items ([`row_items`]), `spacing` their springs. Where the measure ends its line this
/// asks for no more than [`super::breaking::line_tail`] does: the bar line and the next
/// measure's lead-in take up the gap.
pub fn joint_rods(k: usize, items: &[Vec<RowItem>], spacing: &[MeasureSpacing], gaps: &[f32]) -> Vec<JointRod> {
    let own = &items[k];
    if own.is_empty() {
        return Vec::new();
    }
    let (least, natural) = (spacing[k].positions(GIVE_FORCE), spacing[k].positions(0.0));
    let mut out: Vec<JointRod> = Vec::new();
    for p in own {
        // The last of its lane in the measure; texts of one note stand above each other.
        if own.iter().any(|q| q.lane == p.lane && q.from.x(&natural) > p.from.x(&natural) + 0.01) {
            continue;
        }
        // From the end of measure k to the next item of the lane.
        let (mut lo, mut nat) = (gaps[k], gaps[k]);
        for j in k + 1..items.len() {
            if lo >= p.right {
                break;
            }
            let first = |pos: &[f32]| {
                items[j].iter().filter(|q| q.lane == p.lane).map(|q| q.from.x(pos) + q.left).fold(f32::INFINITY, f32::min)
            };
            if items[j].iter().any(|q| q.lane == p.lane) {
                lo += first(&spacing[j].positions(GIVE_FORCE));
                nat += first(&spacing[j].positions(0.0));
                let (a, b) = (p.right - lo, p.right - nat);
                // From the item's place to the body end; one that moves with the end needs more.
                let (from, share) = match p.from {
                    RowAnchor::Column(c) => (Some(c), 0.0),
                    RowAnchor::Start => (None, 0.0),
                    RowAnchor::Middle => (None, 0.5),
                    RowAnchor::Between(c, None, share) => (c, share),
                    RowAnchor::Between(_, Some(c), _) => {
                        // Before a column: the room after that column.
                        let d = least.get(c).copied().unwrap_or(0.0) - p.from.x(&least);
                        out.push(JointRod { from: Some(c), least: a - d, natural: b - d });
                        break;
                    }
                };
                out.push(JointRod { from, least: a / (1.0 - share), natural: b / (1.0 - share) });
                break;
            }
            lo += spacing[j].force.min_width() + gaps[j];
            nat += spacing[j].natural() + gaps[j];
        }
    }
    out.retain(|r| r.least > 0.0);
    out
}

/// The boxes of the scripts on `side` of `note`, from the note outwards, placed as [`draw`]
/// stacks them with no slur in the way, staff coordinates, each with whether it is an ornament
/// or a fermata. For the slur stage: a slur that would push them far from their note ends
/// beyond them instead ([`super::slurs::MARK_PUSH`], [`super::slurs::ORNAMENT_PUSH`]).
pub fn end_scripts(view: &SystemView, note: &PlacedNote, side: Dir) -> Vec<(Rect, bool)> {
    if !view.event(note).marks.iter().any(|m| matches!(m, Mark::Articulation { .. } | Mark::Fingering { .. })) {
        return Vec::new();
    }
    let font = view.ctx.font;
    let staves = view.ctx.piece.staves.len().max(1);
    let staff = note.staff.min(staves - 1);
    let mut outlines = vec![Outline::new(); staves];
    outlines[staff] = Outline::from_items(view.drawn.get(staff).into_iter().flatten(), font);
    let mut st = Stage::new(view, outlines);
    for it in view.drawn_with(staff, Role::Stem).filter(|it| it.element == note.element) {
        if let (Some(e), Shape::Line { x0, y0, y1, .. }) = (it.element, &it.shape) {
            st.stems.insert(e, (*x0, y0.min(*y1)));
            st.stems.insert(e | DOWN_END, (*x0, y0.max(*y1)));
        }
    }
    let list = st.note_scripts(note);
    let mine: Vec<&NoteScript> = list.iter().filter(|s| s.side == side).collect();
    if mine.is_empty() {
        return Vec::new();
    }
    let (cx, anchor) = st.anchor(note, side);
    let at = At { cx, element: note.element, scale: note.note.scale };
    let mut scripts: Vec<Script> = mine.iter().map(|s| st.script(note, s, side, at)).collect();
    st.centre_changes(note, side, &mut scripts);
    // One at a time: each call draws one script (all its glyphs).
    let mut near = anchor + SCRIPT_PAD;
    let mut boxes = Vec::new();
    for (script, s) in scripts.iter().zip(&mine) {
        let drawn = st.out.len();
        near = st.stack_from(staff, near, side, std::slice::from_ref(script));
        let ink = st.out[drawn..].iter().map(|it| item_bounds(&it.shape, font)).reduce(|a, b| a.union(&b));
        boxes.extend(ink.map(|b| (b, s.rank >= RANK_ORNAMENT)));
    }
    boxes
}

/// How far a slur drawn as `slur` pushes a script on `side` whose box, placed with no slur, is
/// `script` ([`end_scripts`]): the slur's outline as [`draw`] sees it, with the scripts' own
/// paddings. For the slur stage ([`super::slurs::MARK_PUSH`]).
pub fn slur_push(font: &Font, slur: &Shape, script: Rect, side: Dir) -> f32 {
    let mut outline = Outline::new();
    outline.add_shape(slur, font);
    outline.clear_shift(script, side, SCRIPT_PAD, SCRIPT_HPAD)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::bravura;

    #[test]
    fn local_glyphs_match_the_font() {
        // Each code point's outline must fill the box the metadata gives for its name; a wrong
        // code point would not.
        let font = bravura();
        let meta: serde_json::Value = serde_json::from_str(include_str!("../../fonts/bravura/Bravura.json")).unwrap();
        for (name, code) in LOCAL_GLYPHS {
            let b = &meta["glyphBBoxes"][name];
            assert!(b.is_object(), "{name} missing in the metadata");
            let (sw, ne) = (&b["bBoxSW"], &b["bBoxNE"]);
            let want = Rect::new(
                sw[0].as_f64().unwrap() as f32,
                -ne[1].as_f64().unwrap() as f32,
                ne[0].as_f64().unwrap() as f32,
                -sw[1].as_f64().unwrap() as f32,
            );
            let got = crate::font::path_bounds(&font.outline(*code)).unwrap_or_else(|| panic!("{name}: no outline"));
            for (a, b) in [(got.x0, want.x0), (got.y0, want.y0), (got.x1, want.x1), (got.y1, want.y1)] {
                assert!((a - b).abs() < 0.05, "{name} U+{code:04X}: outline {got:?}, metadata {want:?}");
            }
        }
    }

    #[test]
    fn exported_lists_are_what_the_lookups_read() {
        let unique = |names: &[&str]| names.iter().collect::<HashSet<_>>().len() == names.len();
        assert!(unique(script_names()) && script_names().iter().all(|n| script_def(n).is_some()));
        assert_eq!(script_names().len(), SCRIPTS.len());
        assert!(unique(dynamic_names()));
        for d in dynamic_names() {
            match dynamic_glyph(d) {
                Some(g) => assert_eq!(dynamic_of_glyph(g), Some(*d)),
                // Drawn letter by letter: every letter has a glyph.
                None => assert!(LETTER_DYNAMICS.contains(d) && d.chars().all(|c| dynamic_letter(c).is_some()), "{d}"),
            }
        }
    }

    #[test]
    fn letter_dynamics_take_the_fonts_spacing_of_each_pair() {
        use crate::font::emmentaler;
        let (b, e) = (bravura(), emmentaler());
        let (s, p, f) = (smufl::DYNAMIC_SFORZANDO, smufl::DYNAMIC_PIANO, smufl::DYNAMIC_FORTE);
        // Bravura has no kerning data: its two-letter glyphs show how it sets a pair.
        assert!((letter_kern(b, f, f) - (b.advance(smufl::DYNAMIC_FF) - 2.0 * b.advance(f))).abs() < 1e-4);
        assert!(letter_kern(b, f, f) < -0.4, "Bravura's ff is tight");
        assert_eq!(letter_kern(b, s, p), 0.0, "no sp glyph");
        // Emmentaler: LilyPond's own kerning of its font, s p set apart.
        assert!((letter_kern(e, s, p) - 0.348).abs() < 1e-3);
        assert!((letter_kern(e, f, f) + 0.152).abs() < 1e-3);
        // sff: s, then f, then f, each at the advance before it plus the pair's kerning.
        for font in [b, e] {
            let (letters, width) = dynamic_letters(font, "sff");
            let codes: Vec<u32> = letters.iter().map(|l| l.0).collect();
            assert_eq!(codes, [s, f, f]);
            let want = font.advance(s) + letter_kern(font, s, f);
            assert!((letters[1].1 - want).abs() < 1e-4);
            assert!((width - (letters[2].1 + font.advance(f))).abs() < 1e-4);
            assert_eq!(letter_dynamic_width(font, "sff"), Some(width));
            assert_eq!(letter_dynamic_width(font, "ff"), None);
        }
    }

    #[test]
    fn dashes_fill_the_line_from_its_start() {
        let d = dashes(1.0, 4.0, -2.0, DASH, DASH_PERIOD, DASH_WIDTH);
        let starts: Vec<f32> = d.iter().map(|s| if let Shape::Line { x0, .. } = s { *x0 } else { f32::NAN }).collect();
        assert_eq!(starts, vec![1.0, 2.5]);
        assert!(dashes(1.0, 1.2, 0.0, DASH, DASH_PERIOD, DASH_WIDTH).is_empty());
    }

    #[test]
    fn scripts_dynamics_and_letters() {
        for n in ["staccato", "tenuto", "accent", "marcato", "staccatissimo", "portato", "fermata", "trill", "prall", "mordent", "turn"] {
            assert!(script_def(n).is_some(), "{n}");
        }
        assert_eq!(script_def("staccato").unwrap().fit, Fit::Space);
        assert_eq!(script_def("accent").unwrap().fit, Fit::Outside);
        assert!(script_def("staccato").unwrap().rank < script_def("accent").unwrap().rank);
        assert!(script_def("accent").unwrap().rank < script_def("trill").unwrap().rank);
        assert!(script_def("trill").unwrap().rank < script_def("fermata").unwrap().rank);
        for d in ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "fp", "sf", "sfz"] {
            assert!(dynamic_glyph(d).is_some(), "{d}");
        }
        assert!(dynamic_glyph("rfzp").is_none());
        assert!(script_def("sforzato").is_none());
        assert_eq!(rehearsal_letters(1), "A");
        assert_eq!(rehearsal_letters(8), "H");
        assert_eq!(rehearsal_letters(9), "J");
        assert_eq!(rehearsal_letters(25), "Z");
        assert_eq!(rehearsal_letters(26), "AA");
        assert_eq!(hairpin_opening(20.0), HAIRPIN_OPEN_MAX);
        assert_eq!(hairpin_opening(2.0), HAIRPIN_OPEN_MIN);
    }

    /// A spanner as (branch, start (bar, event), end (bar, event)).
    type Paired = (u8, (usize, usize), Option<(usize, usize)>);

    /// The spanners of one staff's bars.
    fn paired(bars: &[&str]) -> Vec<Paired> {
        let mut src = String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
        for (k, b) in bars.iter().enumerate() {
            src.push_str(&format!("m.{} = {{ {b} }}\n", k + 1));
        }
        let refs: String = (1..=bars.len()).map(|k| format!("\\m.{k} | ")).collect();
        src.push_str(&format!("m = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} }}\n"));
        let piece = crate::front::build(&src).unwrap_or_else(|e| panic!("{e}")).0;
        spanners(&piece).into_iter().map(|s| (s.branch, (s.start.0, s.start.2), s.end.map(|e| (e.0, e.2)))).collect()
    }

    #[test]
    fn spanners_pair_per_branch() {
        // Each branch keeps its own: the other branch's start or dynamic does not end it.
        assert_eq!(
            paired(&["<< { c''2\\< d''2 } \\\\ { a'4 b'4\\< c''2 } >>", "<< { e''1\\f } \\\\ { c''1\\f } >>"]),
            [(1, (0, 0), Some((1, 0))), (2, (0, 3), Some((1, 1)))]
        );
        // Two at once, the other branch's dynamics in between.
        assert_eq!(
            paired(&["<< { c''1\\< } \\\\ { a'2\\p b'2\\f } >>", "<< { d''2 e''2\\ff } \\\\ { c''1\\p } >>"]),
            [(1, (0, 0), Some((1, 1)))]
        );
        // A branch ends the stream's, when it has none of its own.
        assert_eq!(paired(&["c''2\\< << { d''2\\f } \\\\ { b'2 } >>"]), [(0, (0, 0), Some((0, 1)))]);
        // The stream ends every branch's.
        assert_eq!(
            paired(&["<< { d''4\\< e''4 f''4 g''4 } \\\\ { c''4 d''4\\< e''4 f''4 } >>", "a''1\\f"]),
            [(1, (0, 0), Some((1, 0))), (2, (0, 5), Some((1, 0)))]
        );
        // A new spanner ends the one before; an event's last start opens.
        assert_eq!(paired(&["c''4\\< d''4\\> e''2\\f"]), [(0, (0, 0), Some((0, 1))), (0, (0, 1), Some((0, 2)))]);
        let piece = crate::front::build(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\nm.1 = { c''2\\>\\< d''2\\f }\nm = { \\clef treble \\time 4/4 \\m.1 | }\n\\score { \\new Staff \\m \\layout {} }\n",
        )
        .unwrap()
        .0;
        let s = spanners(&piece);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].span, s[0].start.3, s[0].end.map(|e| e.2)), (Span::Hairpin { cresc: true }, 1, Some(1)));
        // Nothing ends it.
        assert_eq!(paired(&["c''1\\<", "d''1", "R1"]), [(0, (0, 0), None)]);
        assert_eq!(paired(&["<< { c''1\\< } \\\\ { a'1\\p } >>", "d''1"]), [(1, (0, 0), None)]);
    }

    #[test]
    fn spaces_inside_the_staff() {
        // Below a head on the second line: the next space outward is the one under the staff.
        assert_eq!(snap_to_space(3.87, 0.0, 4.0, Dir::Down), 4.5);
        assert_eq!(snap_to_space(3.3, 0.0, 4.0, Dir::Down), 3.5);
        assert_eq!(snap_to_space(3.5, 0.0, 4.0, Dir::Down), 3.5);
        assert_eq!(snap_to_space(1.13, 0.0, 4.0, Dir::Up), 0.5);
        assert_eq!(snap_to_space(0.13, 0.0, 4.0, Dir::Up), -0.5);
        // Outside: unchanged.
        assert_eq!(snap_to_space(5.9, 0.0, 4.0, Dir::Down), 5.9);
        assert_eq!(snap_to_space(-1.2, 0.0, 4.0, Dir::Up), -1.2);
    }
}
