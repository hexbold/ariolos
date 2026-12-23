//! The engraved result: pages of systems of drawing items. Output writers ([`crate::svg`],
//! [`crate::pdf`]) and the checks read only this.
//!
//! Coordinates are staff spaces (sp), x right, y down. A system's items are relative to the
//! system origin (left end of its top staff's top line); [`System::origin`] places the system
//! on its page (or on the endless strip).

/// Everything engraved from one piece.
#[derive(Debug, Clone, Default)]
pub struct Engraving {
    pub pages: Vec<Page>,
    /// Every event of the source (bar variables' notes, chords, rests, spacers): the drawn
    /// ones (notes, rests) first, in measure, voice and event order, then the spacers. Items
    /// refer to them by index: [`Item::element`] only to drawn ones, [`Addr`] to any.
    pub elements: Vec<Element>,
    pub staff_space_mm: f32,
    /// What the layout could not do as asked, said where it happened (a system taller than its
    /// page even with its staves at their least distances: `layout.overfull`).
    pub warnings: Vec<crate::Error>,
}

impl Engraving {
    /// The address of an item as text (README, "Addresses"), e.g. `n:upper.12:3/h1`; empty
    /// for [`Target::None`]. Derivedness is not part of the text ([`Addr::derived`]).
    pub fn address(&self, a: &Addr) -> String {
        let mut s = String::new();
        self.write_address(&mut s, &a.target);
        s
    }

    /// [`Engraving::address`] appended to `out`.
    pub fn write_address(&self, out: &mut String, t: &Target) {
        use std::fmt::Write as _;
        match *t {
            Target::None => {}
            Target::Event { element, part } => {
                out.push_str("n:");
                match self.elements.get(element as usize) {
                    Some(e) => out.extend(e.id.chars().map(|c| if c.is_whitespace() { '_' } else { c })),
                    None => {
                        let _ = write!(out, "?{element}");
                    }
                }
                let _ = match part {
                    EventPart::Whole => Ok(()),
                    EventPart::Head(k) => write!(out, "/h{k}"),
                    EventPart::Mark(k) => write!(out, "/m{k}"),
                    EventPart::Tie(k) => write!(out, "/t{k}"),
                    EventPart::Beam => write!(out, "/beam"),
                    EventPart::Tuplet(0) => write!(out, "/tuplet"),
                    EventPart::Tuplet(k) => write!(out, "/tuplet.{k}"),
                    EventPart::Label => write!(out, "/label"),
                };
            }
            Target::Syllable { line, syllable, part } => {
                let _ = write!(out, "l:{line}:{syllable}");
                out.push_str(match part {
                    SyllablePart::Text => "",
                    SyllablePart::Hyphen => "/hyphen",
                    SyllablePart::Extender => "/extender",
                    SyllablePart::Stanza => "/stanza",
                });
            }
            Target::Measure { label, part } => {
                let _ = write!(out, "m:{label}");
                let _ = match part {
                    MeasurePart::Whole => Ok(()),
                    MeasurePart::Tempo => write!(out, "/tempo"),
                    MeasurePart::TempoChange(k) => write!(out, "/tempo.{k}"),
                    MeasurePart::Mark => write!(out, "/mark"),
                    MeasurePart::BarMark(k) => write!(out, "/mark.{k}"),
                    MeasurePart::Clef(s) => write!(out, "/clef@{s}"),
                    MeasurePart::ClefChange { staff, change } => write!(out, "/clef@{staff}.{change}"),
                    MeasurePart::Ottava(s) => write!(out, "/ottava@{s}"),
                    MeasurePart::OttavaChange { staff, change } => write!(out, "/ottava@{staff}.{change}"),
                    MeasurePart::Key(s) => write!(out, "/key@{s}"),
                    MeasurePart::Time => write!(out, "/time"),
                    MeasurePart::Bar => write!(out, "/bar"),
                };
            }
            Target::Repeat { repeat, part } => {
                let _ = match part {
                    RepeatPart::Start => write!(out, "r:{repeat}/start"),
                    RepeatPart::End => write!(out, "r:{repeat}/end"),
                    RepeatPart::Ending(j) => write!(out, "r:{repeat}/e{j}"),
                    RepeatPart::EndingEnd(j) => write!(out, "r:{repeat}/e{j}/end"),
                };
            }
            Target::Staff { staff, part } => {
                let _ = write!(out, "s:{staff}{}", part.suffix());
            }
            Target::Group { group, part } => {
                let _ = write!(out, "g:{group}{}", part.suffix());
            }
            Target::Header(f) => {
                out.push_str("h:");
                out.push_str(f.name());
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Page {
    /// Page size in sp (endless view: the strip's size).
    pub width: f32,
    pub height: f32,
    /// Titles, page numbers: page coordinates.
    pub items: Vec<Item>,
    pub systems: Vec<System>,
}

#[derive(Debug, Clone, Default)]
pub struct System {
    pub origin: (f32, f32),
    /// Measure index range covered, inclusive.
    pub first_measure: usize,
    pub last_measure: usize,
    /// The staves the system shows, as indices into [`crate::ir::Piece::staves`], top to bottom.
    /// Empty means all of them, in order: every system of a score engraved without hiding or
    /// combining. [`System::staff_tops`] has one entry per shown staff, in this order.
    pub staves: Vec<u16>,
    /// y of each shown staff's top line, relative to the system origin.
    pub staff_tops: Vec<f32>,
    /// x of each measure's start and of its closing bar line's left edge, relative to the system
    /// origin, for `first_measure..=last_measure` in order. A measure starts after the bar
    /// line before it (the system's first: after the clef, key and time at the line start).
    pub measure_x: Vec<(f32, f32)>,
    pub items: Vec<Item>,
}

impl System {
    /// y of the top line of the piece's staff number `staff`, relative to the system origin;
    /// `None` when the system does not show it.
    pub fn top_of(&self, staff: usize) -> Option<f32> {
        let position = if self.staves.is_empty() {
            staff
        } else {
            self.staves.iter().position(|&s| usize::from(s) == staff)?
        };
        self.staff_tops.get(position).copied()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub shape: Shape,
    pub role: Role,
    /// Index into [`Engraving::elements`] for items that belong to a note or rest.
    pub element: Option<u32>,
    /// Staff index the item belongs to, if any.
    pub staff: Option<u16>,
    /// What the item shows in the source: every engraved item has one (README, "Addresses").
    pub addr: Addr,
}

/// The address of an item: the editable thing in the source it shows (`target`), and whether
/// the item is only derived from it (`derived`: staff and ledger lines, bar numbers, the system
/// start bar, braces and brackets, a clef or key repeated at a line start, courtesy changes at
/// a line end, the slur a grace note implies). The UI selects the target either way; a
/// derived item is no edit of its own. Written as text by [`Engraving::address`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Addr {
    pub target: Target,
    pub derived: bool,
}

impl Addr {
    /// No address: only scenes built by hand have it ([`crate::checks`] reports it).
    pub const NONE: Addr = Addr { target: Target::None, derived: false };

    /// The item is the target itself (or a piece of it).
    pub fn of(target: Target) -> Addr {
        Addr { target, derived: false }
    }

    /// The item is drawn because of the target.
    pub fn derived(target: Target) -> Addr {
        Addr { target, derived: true }
    }

    pub fn is_none(&self) -> bool {
        self.target == Target::None
    }
}

/// What in the source an item shows, by what the IR knows ([`crate::ir`]); the text form of
/// each variant in its comment (README, "Addresses"). Indices count from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Target {
    #[default]
    None,
    /// `n:<stream>.<label>:<index>[/part]`: an event of a bar variable by its element
    /// ([`Engraving::elements`], whose id is `stream.label:index`).
    Event { element: u32, part: EventPart },
    /// `l:<line>:<syllable>[/hyphen|/extender]`: a syllable of [`crate::ir::Piece::lyrics`].
    Syllable { line: u16, syllable: u32, part: SyllablePart },
    /// `m:<label>[/part]`: a measure by its bar label ([`crate::ir::Measure::label`]).
    Measure { label: u32, part: MeasurePart },
    /// `r:<repeat>/<part>`: a `\repeat volta` of [`crate::ir::Piece::repeats`].
    Repeat { repeat: u16, part: RepeatPart },
    /// `s:<staff>[/name|/short]`: a staff of [`crate::ir::Piece::staves`].
    Staff { staff: u16, part: NamePart },
    /// `g:<group>[/name|/short]`: a group of [`crate::ir::Piece::groups`] (a piano's names sit
    /// on its group).
    Group { group: u16, part: NamePart },
    /// `h:<field>`: a `\header` field.
    Header(HeaderField),
}

/// Part of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventPart {
    /// The event itself (rest, stem, flag, dots, grace slash; nothing after the id).
    Whole,
    /// `/h<k>`: head `k` of the chord in source order ([`crate::ir::EventKind::Chord`]), with
    /// its accidental.
    Head(u16),
    /// `/m<k>`: post-event `k` ([`crate::ir::Event::marks`]): articulation, dynamic, hairpin,
    /// text, slur (its start), fingering, tremolo, arpeggio, pedal mark.
    Mark(u16),
    /// `/t<k>`: the tie that starts at head `k`.
    Tie(u16),
    /// `/beam`: the beam group that starts with this event.
    Beam,
    /// `/tuplet`, `/tuplet.1`, …: tuplets starting at this event, outermost first.
    /// An inner tuplet starting on a later event has that event's plain `/tuplet`.
    Tuplet(u16),
    /// `/label`: the part label of a combined staff (`a2`, `1.`, `2.`;
    /// [`crate::ir::Event::part_label`]). Derived: it is no part of the source.
    Label,
}

/// Part of a syllable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyllablePart {
    Text,
    /// The verse label before this syllable.
    Stanza,
    /// `--` after it.
    Hyphen,
    /// `__` after it.
    Extender,
}

/// Part of a measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MeasurePart {
    /// The measure (bar numbers, the system start bar).
    Whole,
    /// `/tempo`: [`crate::ir::Measure::tempo`].
    Tempo,
    /// `/tempo.<k>`: [`crate::ir::Measure::tempo_changes`]`[k]`.
    TempoChange(u16),
    /// `/mark`: rehearsal mark or section label.
    Mark,
    /// `/mark.<k>`: [`crate::ir::Measure::bar_marks`]`[k]`, a text or sign at one of the
    /// measure's bar lines (`\textMark`, `\jump`, `\fine`, `\segnoMark` ...).
    BarMark(u16),
    /// `/clef@<staff>`: the clef set at the measure's start.
    Clef(u16),
    /// `/clef@<staff>.<k>`: [`crate::ir::Measure::clef_changes`]`[k]` inside the measure.
    ClefChange { staff: u16, change: u16 },
    /// `/ottava@<staff>`: written octave setting at the measure start.
    Ottava(u16),
    /// `/ottava@<staff>.<k>`: the indexed mid-measure setting.
    OttavaChange { staff: u16, change: u16 },
    /// `/key@<staff>`.
    Key(u16),
    /// `/time`.
    Time,
    /// `/bar`: the bar line at the measure's end (`\bar`), unless it is a repeat sign.
    Bar,
}

/// Part of a repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepeatPart {
    /// `/start`: the `.|:` sign.
    Start,
    /// `/end`: the `:|.` sign after the repeated music (a repeat without endings).
    End,
    /// `/e<j>`: the volta bracket of ending `j`.
    Ending(u16),
    /// `/e<j>/end`: the `:|.` sign after ending `j`.
    EndingEnd(u16),
}

/// Part of a staff or group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamePart {
    /// The staff or group itself (staff lines, ledger lines, braces, brackets).
    Whole,
    /// `/name`: `instrumentName`.
    Name,
    /// `/short`: `shortInstrumentName`.
    Short,
}

impl NamePart {
    fn suffix(self) -> &'static str {
        match self {
            NamePart::Whole => "",
            NamePart::Name => "/name",
            NamePart::Short => "/short",
        }
    }
}

/// A printed `\header` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeaderField {
    Dedication,
    Title,
    Subtitle,
    Subsubtitle,
    Poet,
    Composer,
    Meter,
    Arranger,
    Piece,
    Opus,
    Copyright,
}

impl HeaderField {
    /// Every field, in reading order down the first page.
    pub const ALL: [HeaderField; 11] = [
        HeaderField::Dedication,
        HeaderField::Title,
        HeaderField::Subtitle,
        HeaderField::Subsubtitle,
        HeaderField::Poet,
        HeaderField::Composer,
        HeaderField::Meter,
        HeaderField::Arranger,
        HeaderField::Piece,
        HeaderField::Opus,
        HeaderField::Copyright,
    ];

    /// The field's name in `\header` and in its address (`h:<name>`).
    pub fn name(self) -> &'static str {
        match self {
            HeaderField::Dedication => "dedication",
            HeaderField::Title => "title",
            HeaderField::Subtitle => "subtitle",
            HeaderField::Subsubtitle => "subsubtitle",
            HeaderField::Poet => "poet",
            HeaderField::Composer => "composer",
            HeaderField::Meter => "meter",
            HeaderField::Arranger => "arranger",
            HeaderField::Piece => "piece",
            HeaderField::Opus => "opus",
            HeaderField::Copyright => "copyright",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A SMuFL glyph by code point, its origin at (x, y); `scale` 1.0 = full size (grace and
    /// cue notes are smaller).
    Glyph { code: u32, x: f32, y: f32, scale: f32 },
    /// A stroked straight line (staff lines, stems, ledger lines, bar lines).
    Line { x0: f32, y0: f32, x1: f32, y1: f32, width: f32 },
    /// A filled polygon (beams are parallelograms).
    Polygon { points: Vec<(f32, f32)> },
    /// A filled path (ties and slurs as crescents, braces).
    Path { cmds: Vec<PathCmd> },
    Text { text: String, x: f32, y: f32, size: f32, style: TextStyle, anchor: TextAnchor },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    Move(f32, f32),
    Line(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    Regular,
    Italic,
    Bold,
    BoldItalic,
}

impl TextStyle {
    /// This style set in italics too (`\italic` on a bold text gives bold italic).
    pub fn with_italic(self) -> TextStyle {
        match self {
            TextStyle::Regular | TextStyle::Italic => TextStyle::Italic,
            TextStyle::Bold | TextStyle::BoldItalic => TextStyle::BoldItalic,
        }
    }

    /// This style set in bold too.
    pub fn with_bold(self) -> TextStyle {
        match self {
            TextStyle::Regular | TextStyle::Bold => TextStyle::Bold,
            TextStyle::Italic | TextStyle::BoldItalic => TextStyle::BoldItalic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnchor {
    Start,
    Middle,
    End,
}

/// What an item is, for checks, styling and hit-testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    StaffLine,
    LedgerLine,
    BarLine,
    Clef,
    KeySignature,
    TimeSignature,
    NoteHead,
    Stem,
    Flag,
    Beam,
    Accidental,
    Dot,
    Rest,
    Tie,
    Slur,
    Glissando,
    /// Octave number, dashed continuation and closing hook.
    Ottava,
    Articulation,
    Dynamic,
    Hairpin,
    Text,
    Tempo,
    /// Rehearsal marks, section labels and the segno and coda signs at a bar line.
    RehearsalMark,
    /// A text at a bar line: `\textMark`, `\textEndMark`, `\jump`, `\fine`.
    TextMark,
    Tuplet,
    InstrumentName,
    Brace,
    Bracket,
    SystemBar,
    Lyric,
    /// The slash through an acciaccatura or slashed grace's stem and flag.
    GraceSlash,
    /// Volta bracket of a repeat ending: line, hooks and number.
    Volta,
    Title,
    Other,
}

/// An event of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// `stream.label:index` ([`crate::ir::SrcRef::id`]).
    pub id: String,
    pub stream: String,
    pub label: u32,
    pub index: u32,
    /// Onset in its measure (a grace note's is its main note's); `None` for a whole-bar rest,
    /// which is centred in its measure. For the checks; not serialised.
    pub onset: Option<ariolos_score::frac::Frac>,
}

/// Axis-aligned box in sp: x0 <= x1, y0 <= y1 (y down).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect { x0: x0.min(x1), y0: y0.min(y1), x1: x0.max(x1), y1: y0.max(y1) }
    }

    pub fn translate(&self, dx: f32, dy: f32) -> Rect {
        Rect { x0: self.x0 + dx, y0: self.y0 + dy, x1: self.x1 + dx, y1: self.y1 + dy }
    }

    pub fn union(&self, o: &Rect) -> Rect {
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    /// Overlap area; zero when the boxes only touch.
    pub fn overlap(&self, o: &Rect) -> f32 {
        let w = self.x1.min(o.x1) - self.x0.max(o.x0);
        let h = self.y1.min(o.y1) - self.y0.max(o.y0);
        if w > 0.0 && h > 0.0 {
            w * h
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(staves: &[u16], tops: &[f32]) -> System {
        System { staves: staves.to_vec(), staff_tops: tops.to_vec(), ..System::default() }
    }

    #[test]
    fn top_of_is_staff_tops_when_the_system_names_no_staves() {
        let all = system(&[], &[0.0, 9.0, 18.5]);
        for staff in 0..5 {
            assert_eq!(all.top_of(staff), all.staff_tops.get(staff).copied(), "{staff}");
        }
        assert_eq!((all.top_of(2), all.top_of(3)), (Some(18.5), None));
        assert_eq!(System::default().top_of(0), None);
    }

    #[test]
    fn top_of_finds_a_shown_staff_by_its_number() {
        let some = system(&[1, 4, 5], &[0.0, 8.5, 17.0]);
        assert_eq!(
            (0..7).map(|staff| some.top_of(staff)).collect::<Vec<_>>(),
            [None, Some(0.0), None, None, Some(8.5), Some(17.0), None]
        );
        // A listed staff without a top (a malformed scene) is not found either.
        assert_eq!(system(&[3, 4], &[1.0]).top_of(4), None);
    }

    #[test]
    fn a_part_label_is_addressed_as_slash_label() {
        let eng = Engraving {
            elements: vec![Element { id: "flute one.3:2".into(), stream: "flute one".into(), label: 3, index: 2, onset: None }],
            ..Engraving::default()
        };
        let label = Addr::derived(Target::Event { element: 0, part: EventPart::Label });
        assert_eq!(eng.address(&label), "n:flute_one.3:2/label");
        // Derivedness is not part of the text.
        assert_eq!(eng.address(&Addr::of(label.target)), "n:flute_one.3:2/label");
        let head = Addr::of(Target::Event { element: 0, part: EventPart::Head(0) });
        assert_eq!(eng.address(&head), "n:flute_one.3:2/h0");
    }
}
