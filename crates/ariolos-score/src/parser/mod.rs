//! LilyPond (Ariolos subset) to score model, on top of the `ariolos-lex` token stream.
//!
//! For a source the parser gives the model, the level-1 findings, the `\score` end offset and
//! the head-token offsets, or refuses it with a [`Category`]. It is total over its input: inside
//! a bar anything outside the grammar makes the whole bar a text-only (level-3) bar; outside
//! bars an unparseable construct becomes verbatim text, token run by token run.
//!
//! [`Category::Unrepresentable`] refuses a value beyond the model types' bounds, such as a
//! 256th note, a zero scale factor or more than 32 dots; [`Category::TooDeep`] and
//! [`Category::TooLarge`] are bounds of the parser.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::ops::Range;

use ariolos_lex::{Kind, Mode, Token};
use serde::Serialize;

use crate::model::*;
use crate::notenames::NoteNames;

mod blocks;
mod chordmode;
mod music;
mod text;
mod voicing;

use text::*;

pub use text::fraction_value;
/// Whether `\name` after an event is one of its post-events (the engraver finds the source
/// tokens of post-events with it, `ariolos-engrave` `source.rs`).
pub use text::is_post_command;
/// A string literal's text as LilyPond reads it (`"A\nB"` is `A`, a line feed, `B`); the
/// printer's `quote` writes it back.
pub use text::unquote;

/// Largest accepted source text in bytes.
pub const MAX_SOURCE_BYTES: usize = 4 * 1024 * 1024;

/// Deepest accepted nesting of music, blocks and post-event chains.
pub const MAX_DEPTH: usize = 100;

/// Why a source cannot be represented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// `\language` is not `"english"`.
    Language,
    /// Music before any `\language "english"`.
    NoLanguage,
    /// A bar variable is defined twice.
    DuplicateBar,
    /// A closing bracket that does not close the open construct.
    Unbalanced,
    /// The input ends inside a construct.
    Unterminated,
    /// Input outside the grammar that neither a text-only bar nor verbatim text can hold.
    Malformed,
    /// The model would hold a value outside the schema.
    Unrepresentable,
    /// Nesting deeper than [`MAX_DEPTH`].
    TooDeep,
    /// Source longer than [`MAX_SOURCE_BYTES`].
    TooLarge,
}

impl Category {
    pub fn code(self) -> &'static str {
        match self {
            Category::Language => "language",
            Category::NoLanguage => "no_language",
            Category::DuplicateBar => "duplicate_bar",
            Category::Unbalanced => "unbalanced",
            Category::Unterminated => "unterminated",
            Category::Malformed => "malformed",
            Category::Unrepresentable => "unrepresentable",
            Category::TooDeep => "too_deep",
            Category::TooLarge => "too_large",
        }
    }
}

/// The source cannot be represented as a score model. Carries only the category and a place:
/// messages never quote the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unsupported {
    category: Category,
    offset: Option<usize>,
}

impl Unsupported {
    pub fn category(self) -> Category {
        self.category
    }

    /// Offset (code points) of the token the parser stopped at, or of the end of the text;
    /// `None` when the source was not read ([`Category::TooLarge`]).
    pub fn offset(self) -> Option<usize> {
        self.offset
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unsupported:{}", self.category.code())
    }
}

impl std::error::Error for Unsupported {}

/// A level-1 finding: a normalized spelling or an inherited value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    /// The variable or section it occurred in.
    #[serde(rename = "where")]
    pub location: String,
    pub detail: String,
    /// Offset (code points) of the last token read, and for `L3.text_only` of the token at
    /// which reading the bar note by note stopped.
    #[serde(skip)]
    pub offset: Option<usize>,
}

/// The model with the findings, the `\score` end and the head-token offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub score: Score,
    pub findings: Vec<Finding>,
    /// Offset (code points) of the closing brace of the last `\score` block.
    pub score_end: Option<usize>,
    /// JSON pointer of each note, rest, chord and chord note with the offset (code points) of
    /// its head token, in model order. Notes repeated by `q` or written as a bare duration,
    /// and `\skip`, have none.
    pub positions: Vec<(String, usize)>,
}

/// The music of a text-only bar, read for MusicXML export only: the model keeps the bar as
/// text, so editing stays text-only. The bar is read as free-context music.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBarMusic {
    /// Index into `Score::measures`.
    pub measure: usize,
    pub stream: String,
    pub items: Vec<Item>,
}

/// [`parse_export`]'s result: the model and positions (as for [`parse_detailed`], with the
/// export readings outside bars), the note-name language and the music of text-only bars.
/// Positions of events inside `text_bars[k]` use pointers `/text/{k}/items/...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportParsed {
    pub parsed: Parsed,
    pub names: NoteNames,
    pub text_bars: Vec<TextBarMusic>,
}

/// Parses LilyPond source into a score model.
pub fn parse(source: &str) -> Result<Score, Unsupported> {
    parse_detailed(source).map(|p| p.score)
}

/// [`parse`] with findings, the `\score` end and the head-token offsets.
pub fn parse_detailed(source: &str) -> Result<Parsed, Unsupported> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(Unsupported {
            category: Category::TooLarge,
            offset: None,
        });
    }
    let toks = tokens(source);
    Parser::new(&toks, false).run().map(|(parsed, _)| parsed)
}

/// The parse the MusicXML exporter uses. It reads what LilyPond reads beyond the editor's
/// subset: a file without `\language` (LilyPond's default note names, `nederlands`),
/// `\language "deutsch"` and `"nederlands"` (the same pitches an english spelling gives),
/// `\relative` / `\fixed` music as absolute pitches, `\book` blocks, variables used as
/// post-events, post-events after a space or bar check (after a bar check or a command they
/// move onto the next event, finding `L1.late_post`; where it is not clear which event that
/// is, or there is none, finding `L1.unattached_post`), and the music of text-only bars. A bar
/// is structured or text-only exactly as for [`parse_detailed`] (for an english file the bars
/// and their positions are equal); those readings apply outside bars and inside the
/// text-only bars' music. They also take: `<>` as music of no length whose post-events go
/// onto the event that starts there (`L1.late_post`), post-events after `{ }` onto its last
/// event, `\resetRelativeOctave` inside `\relative`, comments between a command and its
/// argument (moved before the command), and `q` or a bare duration only from the chords and
/// notes of their own top-level definition or `\score` (else verbatim, finding
/// `L1.unresolved`). Refused besides the editor's refusals: `\language` inside music, also
/// in a bar ([`Category::Language`]), and `\addlyrics \with` ([`Category::Malformed`]).
pub fn parse_export(source: &str) -> Result<ExportParsed, Unsupported> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(Unsupported {
            category: Category::TooLarge,
            offset: None,
        });
    }
    let toks = tokens(source);
    let (parsed, export) = Parser::new(&toks, true).run()?;
    let export = export.expect("export state");
    Ok(ExportParsed {
        parsed,
        names: export.names,
        text_bars: export.text_bars,
    })
}

/// The tokens of `source`, Scheme and markup text folded onto one line
/// ([`ariolos_lex::folded`]): the model compares and copies such values as text.
fn tokens(source: &str) -> Vec<Token> {
    let mut toks = ariolos_lex::tokenize(source);
    for t in &mut toks {
        let text = match ariolos_lex::folded(t) {
            std::borrow::Cow::Owned(text) => Some(text),
            std::borrow::Cow::Borrowed(_) => None,
        };
        if let Some(text) = text {
            t.text = text;
        }
    }
    toks
}

// ---- parser state ---------------------------------------------------------------------------------

/// How a parse step failed. `Level3` and `Free` are recovered from (in a bar and in free
/// context); `Hard` refuses the whole file.
#[derive(Debug)]
enum Fail {
    Level3(String),
    Free,
    Hard(Category),
}

type R<T> = Result<T, Fail>;

fn hard<T>(category: Category) -> R<T> {
    Err(Fail::Hard(category))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ctx {
    Bar,
    Free,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RawBase {
    Num(u32),
    Named(Base),
}

/// A scale factor before its bounds are checked; `None` is a number beyond 128 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawScale {
    n: Option<u128>,
    d: Option<u128>,
}

/// A duration with unbounded values; checked when it enters the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawDur {
    base: RawBase,
    dots: usize,
    scale: Option<RawScale>,
}

impl RawDur {
    const QUARTER: RawDur = RawDur {
        base: RawBase::Num(4),
        dots: 0,
        scale: None,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawPitch {
    step: Step,
    alter: Alter,
    octave: Option<i64>,
}

/// A chord note as `q` repeats it (pitch or drum only).
#[derive(Debug, Clone, PartialEq, Eq)]
enum ChordHead {
    Pitch(RawPitch),
    Drum(String),
}

/// What a bare duration repeats: the preceding note or chord (a pitched rest is neither).
#[derive(Debug, Clone, PartialEq, Eq)]
enum LastNote {
    Pitch(RawPitch),
    Drum(String),
    Chord(Vec<ChordHead>),
}

/// The state a bare duration or `q` at the start of a bar repeats.
#[derive(Debug, Clone, Default)]
struct Repeats {
    note: Option<LastNote>,
    chord: Option<Vec<ChordHead>>,
}

/// Export-mode state (see [`parse_export`]).
struct ExportState {
    names: NoteNames,
    text_bars: Vec<TextBarMusic>,
    /// Variables whose value is a post-event (`ped = _\markup { .. }`).
    post_vars: HashSet<String>,
    /// Assigned variables: `\name` reads one also where LilyPond has a built-in of that name
    /// (`coda = { .. }`, then `\coda`).
    vars: HashSet<String>,
    /// Per stream, what the end of its previous bar leaves for a bare duration or `q`.
    stream_repeats: HashMap<String, Repeats>,
    /// Bare durations and `q` read with nothing to repeat.
    unresolved: usize,
    /// What the last of them was (`q` or `duration`).
    last_unresolved: &'static str,
}

/// Export mode: how written octaves become absolute inside `\relative` and `\fixed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Octaves {
    /// The pitch the next one is placed relative to: step and absolute octave.
    Relative(Step, i64),
    /// Octaves added to every written octave.
    Fixed(i64),
}

/// State restored when a level-3 bar or a free-context attempt is abandoned.
struct Mark {
    i: usize,
    default_dur: RawDur,
    log: usize,
    poison: usize,
    octaves: Option<Octaves>,
    carry: Vec<Post>,
    hoisted: usize,
}

struct Parser<'a> {
    toks: &'a [Token],
    i: usize,
    default_dur: RawDur,
    findings: Vec<Finding>,
    location: String,
    last_chord: Option<Vec<ChordHead>>,
    last_note: Option<LastNote>,
    helpers: HashSet<String>,
    score_end: Option<usize>,
    /// One entry per event created, in creation order: its head-token offset, if any.
    log: Vec<Option<usize>>,
    /// Values outside the schema that are part of the model so far.
    poison: usize,
    /// The token of the first of them.
    poison_at: Option<usize>,
    depth: usize,
    /// `Some` in export mode.
    export: Option<ExportState>,
    /// Note names in effect (english outside export mode).
    names: NoteNames,
    /// Export mode: inside `\relative` or `\fixed` music.
    octaves: Option<Octaves>,
    /// Export mode: inside `\chordmode` music.
    chord_mode: bool,
    /// Export mode: the voicing functions around the music being read, outermost first.
    voicing: Vec<crate::voicing::Voicing>,
    /// Export mode: standalone post-events at the end of the music just read, for the event
    /// after it (see `Parser::items`).
    carry: Vec<Post>,
    /// Export mode: comments read between a command and its argument, for the sequence that
    /// holds the command (see [`Parser::hoist_comments`]).
    hoisted: Vec<Comment>,
}

/// Where the events of one top-level unit sit in the log.
type Span = Range<usize>;

/// Measures in label order of first appearance, each bar with its event span.
type Measures = Vec<(String, BTreeMap<String, (Bar, Span)>)>;

impl<'a> Parser<'a> {
    fn new(toks: &'a [Token], export: bool) -> Parser<'a> {
        Parser {
            toks,
            i: 0,
            default_dur: RawDur::QUARTER,
            findings: Vec::new(),
            location: "file".to_string(),
            last_chord: None,
            last_note: None,
            helpers: HashSet::new(),
            score_end: None,
            log: Vec::new(),
            poison: 0,
            poison_at: None,
            depth: 0,
            export: export.then(|| ExportState {
                names: NoteNames::Nederlands,
                text_bars: Vec::new(),
                post_vars: HashSet::new(),
                vars: HashSet::new(),
                stream_repeats: HashMap::new(),
                unresolved: 0,
                last_unresolved: "",
            }),
            names: if export {
                NoteNames::Nederlands
            } else {
                NoteNames::English
            },
            octaves: None,
            chord_mode: false,
            voicing: Vec::new(),
            carry: Vec::new(),
            hoisted: Vec::new(),
        }
    }

    // ---- token helpers --------------------------------------------------------------------------

    fn n(&self) -> usize {
        self.toks.len()
    }

    fn peek(&self, k: usize) -> Option<&'a Token> {
        self.toks.get(self.i + k)
    }

    fn cur(&self) -> Option<&'a Token> {
        self.toks.get(self.i)
    }

    /// The current token; past the end the source is malformed.
    fn take(&mut self) -> R<&'a Token> {
        match self.toks.get(self.i) {
            Some(t) => {
                self.i += 1;
                Ok(t)
            }
            None => hard(Category::Malformed),
        }
    }

    /// The current token exists and has the property `test`.
    fn at(&self, test: impl Fn(&Token) -> bool) -> bool {
        self.cur().is_some_and(test)
    }

    fn at_kind(&self, kind: Kind) -> bool {
        self.cur().is_some_and(|t| t.kind == kind)
    }

    /// The current token is the command `\name`.
    fn at_command(&self, name: &str) -> bool {
        self.cur().is_some_and(|t| is_command(t, name))
    }

    /// The current token exists and follows its predecessor without whitespace.
    fn glued(&self) -> bool {
        self.cur().is_some_and(|t| !t.space)
    }

    fn join(&self, from: usize) -> String {
        join(&self.toks[from..self.i])
    }

    fn find(&mut self, rule: &'static str, detail: String) {
        let offset = self.last_read();
        self.find_at(rule, detail, offset);
    }

    fn find_at(&mut self, rule: &'static str, detail: String, offset: Option<usize>) {
        self.findings.push(Finding {
            rule,
            location: self.location.clone(),
            detail,
            offset,
        });
    }

    /// Offset of the token before the cursor.
    fn last_read(&self) -> Option<usize> {
        self.toks.get(self.i.checked_sub(1)?).map(|t| t.start)
    }

    /// Offset of the token at the cursor, or of the end of the text.
    fn here(&self) -> Option<usize> {
        self.cur()
            .map(|t| t.start)
            .or_else(|| self.toks.last().map(|t| t.end))
    }

    /// Counts a value outside the schema, read just before the cursor.
    fn spoil(&mut self) {
        if self.poison == 0 {
            self.poison_at = self.last_read();
        }
        self.poison += 1;
    }

    fn fail(ctx: Ctx, reason: impl FnOnce() -> String) -> Fail {
        match ctx {
            Ctx::Bar => Fail::Level3(reason()),
            Ctx::Free => Fail::Free,
        }
    }

    fn enter(&mut self) -> R<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return hard(Category::TooDeep);
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn mark(&self) -> Mark {
        Mark {
            i: self.i,
            default_dur: self.default_dur,
            log: self.log.len(),
            poison: self.poison,
            octaves: self.octaves,
            carry: self.carry.clone(),
            hoisted: self.hoisted.len(),
        }
    }

    /// Resets the cursor and the default duration; the events of the abandoned attempt leave
    /// the model.
    fn reset(&mut self, mark: &Mark) {
        self.i = mark.i;
        self.default_dur = mark.default_dur;
        self.log.truncate(mark.log);
        self.poison = mark.poison;
        self.octaves = mark.octaves;
        self.carry.clone_from(&mark.carry);
        self.hoisted.truncate(mark.hoisted);
    }

    /// Export mode, free context: comments between a command and its argument (`\repeat
    /// volta 2 % twice` and the body on the next line, `\tuplet 3/2 %{ x %} { .. }`), which
    /// LilyPond's lexer skips. They move before the command: into the sequence that holds it
    /// (`Parser::items`), or above the top-level value; each move is a finding
    /// `L1.comment_moved`. Elsewhere a comment is not read there.
    fn hoist_comments(&mut self, ctx: Ctx) {
        if self.export.is_none() || ctx != Ctx::Free {
            return;
        }
        while let Some(t) = self.cur() {
            if !is_comment(t) {
                break;
            }
            self.i += 1;
            self.hoisted.push(comment_item(t));
        }
    }

    /// Comments hoisted out of a top-level value go above it, a finding `L1.comment_moved`
    /// (as for those placed in a sequence).
    fn place_hoisted(&mut self, pending: &mut Vec<Top>) {
        if !self.hoisted.is_empty() {
            self.find("L1.comment_moved", String::new());
            pending.extend(self.hoisted.drain(..).map(Top::Comment));
        }
    }

    /// Export mode: [`Parser::hoist_comments`] when the token after the comments at the cursor
    /// is `text` (`\alternative` after a repeat body); else the comments stay.
    fn hoist_comments_before(&mut self, ctx: Ctx, text: &str) {
        let mut j = self.i;
        while self.toks.get(j).is_some_and(is_comment) {
            j += 1;
        }
        if j > self.i && self.toks.get(j).is_some_and(|t| t.text == text) {
            self.hoist_comments(ctx);
        }
    }

    /// Export mode: the absolute pitch of a written note pitch inside `\relative` (LilyPond's
    /// rule: the nearest pitch of that name, within a fourth, then the octave marks) or
    /// `\fixed`. A relative pitch becomes the next reference.
    fn place(&mut self, raw: RawPitch) -> RawPitch {
        let Some(written) = raw.octave else {
            return raw;
        };
        let octave = match self.octaves {
            None => return raw,
            Some(Octaves::Fixed(shift)) => written.saturating_add(shift),
            Some(Octaves::Relative(step, octave)) => {
                let from = octave.saturating_mul(7).saturating_add(step_number(step));
                let delta = (step_number(raw.step) - step_number(step)).rem_euclid(7);
                let near = from + if delta <= 3 { delta } else { delta - 7 };
                let marks = written - 3;
                near.saturating_add(marks.saturating_mul(7)).div_euclid(7)
            }
        };
        let placed = RawPitch {
            octave: Some(octave),
            ..raw
        };
        self.follow(placed);
        placed
    }

    /// Inside `\relative`, the next pitch is placed relative to `p`.
    fn follow(&mut self, p: RawPitch) {
        if let (Some(Octaves::Relative(..)), Some(octave)) = (self.octaves, p.octave) {
            self.octaves = Some(Octaves::Relative(p.step, octave));
        }
    }

    /// Export mode: a top-level definition, expression or `\score` starts with nothing for a
    /// `q` or a bare duration to repeat. LilyPond fills them in per score, in the order its
    /// music plays (`expand-repeat-chords!` and `expand-repeat-notes!` of
    /// `toplevel-music-functions`), so a value read where it is written knows only its own
    /// chords and notes: one with nothing before it in its definition stays unresolved.
    fn fresh_repeats(&mut self) {
        if self.export.is_some() {
            self.last_chord = None;
            self.last_note = None;
        }
    }

    // ---- model values -----------------------------------------------------------------------------

    fn dur(&mut self, raw: RawDur) -> Duration {
        let base = match raw.base {
            RawBase::Num(n) => u8::try_from(n)
                .ok()
                .filter(|n| *n <= 128)
                .map(Base::Fraction),
            RawBase::Named(b) => Some(b),
        };
        let dots = match raw.dots {
            0 => Some(None),
            k => u8::try_from(k).ok().and_then(Dots::new).map(Some),
        };
        let scale = match raw.scale {
            None => Some(None),
            Some(RawScale { n, d }) => {
                let nz = |v: Option<u128>| {
                    v.and_then(|v| u32::try_from(v).ok())
                        .and_then(std::num::NonZeroU32::new)
                };
                match (nz(n), nz(d)) {
                    (Some(a), Some(b)) => Some(Some([a, b])),
                    _ => None,
                }
            }
        };
        match (base, dots, scale) {
            (Some(base), Some(dots), Some(scale)) => Duration { base, dots, scale },
            _ => {
                self.spoil();
                Duration::plain(4)
            }
        }
    }

    fn pitch(&mut self, raw: RawPitch) -> Pitch {
        let octave = match raw.octave {
            None => None,
            Some(o) => match i8::try_from(o) {
                Ok(o) => Some(o),
                Err(_) => {
                    self.spoil();
                    Some(3)
                }
            },
        };
        Pitch {
            step: raw.step,
            alter: raw.alter,
            octave,
        }
    }

    /// An integer the model stores as `T`; out of range poisons the model.
    fn int<T: TryFrom<u128> + Default>(&mut self, text: &str) -> R<T> {
        match ascii_int(text) {
            Ok(v) => Ok(T::try_from(v).unwrap_or_else(|_| {
                self.spoil();
                T::default()
            })),
            Err(IntError::Range) => {
                self.spoil();
                Ok(T::default())
            }
            Err(IntError::Invalid) => hard(Category::Malformed),
        }
    }

    // ---- file level ---------------------------------------------------------------------------------

    fn run(mut self) -> Result<(Parsed, Option<ExportState>), Unsupported> {
        let (category, offset) = match self.file() {
            Ok(parsed) if self.poison == 0 => return Ok((parsed, self.export.take())),
            Ok(_) => (Category::Unrepresentable, self.poison_at),
            Err(Fail::Hard(category)) => (category, self.here()),
            // A failure no bar or verbatim text caught at file level.
            Err(Fail::Free | Fail::Level3(_)) => (Category::Malformed, self.here()),
        };
        Err(Unsupported { category, offset })
    }

    fn file(&mut self) -> R<Parsed> {
        let mut version: Option<String> = None;
        let mut head: Vec<(Top, Span)> = Vec::new();
        let mut tail: Vec<(Top, Span)> = Vec::new();
        let mut measures: Measures = Vec::new();
        let mut measure_index: HashMap<String, usize> = HashMap::new();
        let mut streams: Vec<String> = Vec::new();
        let mut pending: Vec<Top> = Vec::new();
        let mut seen_bar = false;
        let mut last_bar: Option<(usize, String)> = None;
        let mut language: Option<String> = None;
        let mut text_positions: Vec<(String, usize)> = Vec::new();
        // Export mode: open `\book { }` / `\bookpart { }` blocks, read as top-level input.
        let mut books = 0usize;

        fn emit(target: &mut Vec<(Top, Span)>, pending: &mut Vec<Top>, item: Top, span: Span) {
            target.extend(pending.drain(..).map(|c| (c, 0..0)));
            target.push((item, span));
        }

        while self.i < self.n() {
            // What the previous top-level music left ends the music there.
            self.unattached_carry("end of the music");
            let t = &self.toks[self.i];
            // File head: before the first bar variable, comments
            // that a blank line separates from what follows stay in the head; only the run
            // directly above that bar variable becomes its comments.
            if !seen_bar && t.blank {
                head.extend(pending.drain(..).map(|c| (c, 0..0)));
            }
            if is_comment(t) {
                self.i += 1;
                if let (Some((m, prefix)), false, Kind::LineComment) = (&last_bar, t.nl, t.kind) {
                    let bar = &mut measures[*m].1.get_mut(prefix).expect("bar").0;
                    let body = comment_body(t);
                    match bar {
                        Bar::Structured(b) => b.trailing_comment = Some(body),
                        Bar::TextOnly(b) => b.trailing_comment = Some(body),
                    }
                    continue;
                }
                let mut comment = comment_item(t);
                // A blank line after a top-level comment stays (the printer starts a new chunk).
                if self.cur().is_some_and(|n| n.blank) {
                    comment.blank_after = Some(True);
                }
                pending.push(Top::Comment(comment));
                last_bar = None;
                continue;
            }
            last_bar = None;
            if self.export.is_some() {
                if (is_command(t, "book") || is_command(t, "bookpart"))
                    && self.peek(1).is_some_and(|n| n.kind == Kind::BraceOpen)
                {
                    self.i += 2;
                    books += 1;
                    continue;
                }
                if books > 0 && t.kind == Kind::BraceClose {
                    self.i += 1;
                    books -= 1;
                    continue;
                }
            }
            let target = if seen_bar { &mut tail } else { &mut head };
            if is_command(t, "version") {
                self.i += 1;
                let s = self.take()?;
                version = Some(unquote(&s.text));
                target.extend(pending.drain(..).map(|c| (c, 0..0)));
                continue;
            }
            if is_command(t, "language") {
                self.i += 1;
                let s = self.take()?;
                let lang = unquote(&s.text);
                if lang != "english" && self.export.is_none() {
                    return hard(Category::Language);
                }
                let Some(names) = NoteNames::from_name(&lang) else {
                    return hard(Category::Language);
                };
                self.names = names;
                if let Some(e) = &mut self.export {
                    e.names = names;
                }
                language = Some(lang);
                target.extend(pending.drain(..).map(|c| (c, 0..0)));
                continue;
            }
            if language.is_none()
                && self.export.is_none()
                && !(is_command(t, "header") || is_command(t, "paper"))
            {
                return hard(Category::NoLanguage);
            }
            if let Some(name) = self.assignment_name() {
                self.location = name.clone();
                if let Some((prefix, label)) = split_bar_name(&name) {
                    if self.looks_like_bar_body() {
                        let from = self.log.len();
                        let (mut bar, text_music) = self.bar_value(prefix)?;
                        let comments: Vec<String> = pending
                            .drain(..)
                            .map(|c| match c {
                                Top::Comment(c) => c.text,
                                _ => unreachable!("only comments are pending"),
                            })
                            .collect();
                        if !comments.is_empty() {
                            match &mut bar {
                                Bar::Structured(b) => b.comments = Some(comments),
                                Bar::TextOnly(b) => b.comments = Some(comments),
                            }
                        }
                        if !streams.iter().any(|s| s == prefix) {
                            streams.push(prefix.to_string());
                        }
                        let m = *measure_index.entry(label.to_string()).or_insert_with(|| {
                            measures.push((label.to_string(), BTreeMap::new()));
                            measures.len() - 1
                        });
                        if measures[m].1.contains_key(prefix) {
                            return hard(Category::DuplicateBar);
                        }
                        measures[m]
                            .1
                            .insert(prefix.to_string(), (bar, from..self.log.len()));
                        if let (Some(e), Some((items, log))) = (&mut self.export, text_music) {
                            let k = e.text_bars.len();
                            let ptr = format!("/text/{k}");
                            let mut entries = log.iter();
                            for (j, item) in items.iter().enumerate() {
                                walk_item(
                                    item,
                                    format!("{ptr}/items/{j}"),
                                    &mut entries,
                                    &mut text_positions,
                                );
                            }
                            e.text_bars.push(TextBarMusic {
                                measure: m,
                                stream: prefix.to_string(),
                                items,
                            });
                        }
                        seen_bar = true;
                        last_bar = Some((m, prefix.to_string()));
                        continue;
                    }
                }
                let from = self.log.len();
                self.fresh_repeats();
                let value = self.free_value()?;
                self.place_hoisted(&mut pending);
                if is_zero_length(&value) {
                    self.helpers.insert(name.clone());
                }
                if let Some(e) = &mut self.export {
                    // The value is read before the name is bound (`coda = { \coda }`).
                    e.vars.insert(name.clone());
                    if let Item::Verbatim(v) = &value {
                        if v.kind == "other" && v.lily.starts_with(['^', '_', '-']) {
                            e.post_vars.insert(name.clone());
                        }
                    }
                }
                let target = if seen_bar { &mut tail } else { &mut head };
                emit(
                    target,
                    &mut pending,
                    Top::Assign(TopAssign { name, value }),
                    from..self.log.len(),
                );
                continue;
            }
            self.location = "top".to_string();
            let head_kind = match t.text.as_str() {
                _ if t.kind != Kind::Command => None,
                "\\header" => Some(TopHead::Header),
                "\\paper" => Some(TopHead::Paper),
                "\\layout" => Some(TopHead::Layout),
                "\\midi" => Some(TopHead::Midi),
                _ => None,
            };
            if let Some(head_value) = head_kind {
                self.i += 1;
                let items = self.block()?;
                let target = if seen_bar { &mut tail } else { &mut head };
                emit(
                    target,
                    &mut pending,
                    Top::Block(TopBlock {
                        head: head_value,
                        items,
                    }),
                    0..0,
                );
                continue;
            }
            if is_command(t, "score") {
                self.i += 1;
                self.location = "score".to_string();
                let from = self.log.len();
                self.fresh_repeats();
                let items = self.score_block()?;
                let target = if seen_bar { &mut tail } else { &mut head };
                emit(
                    target,
                    &mut pending,
                    Top::Score(ScoreItems { items }),
                    from..self.log.len(),
                );
                continue;
            }
            let from = self.log.len();
            self.fresh_repeats();
            let value = self.free_value()?;
            self.place_hoisted(&mut pending);
            let target = if seen_bar { &mut tail } else { &mut head };
            emit(
                target,
                &mut pending,
                Top::Expr(TopExpr { value }),
                from..self.log.len(),
            );
        }
        self.unattached_carry("end of the music");
        let target = if seen_bar { &mut tail } else { &mut head };
        target.extend(pending.drain(..).map(|c| (c, 0..0)));

        // Canonical order: streams by first measure that holds them.
        let mut first: HashMap<&str, usize> = HashMap::new();
        for (k, (_, bars)) in measures.iter().enumerate() {
            for s in bars.keys() {
                first.entry(s.as_str()).or_insert(k);
            }
        }
        let mut order: Vec<(usize, usize, &String)> = streams
            .iter()
            .enumerate()
            .map(|(k, s)| (first[s.as_str()], k, s))
            .collect();
        order.sort();
        let sorted_streams: Vec<String> = order.into_iter().map(|(_, _, s)| s.clone()).collect();

        let mut positions = self.positions(&head, &tail, &measures);
        if !text_positions.is_empty() {
            positions.extend(text_positions);
            positions.sort();
        }
        let score = Score {
            format: FormatId,
            version: VersionOne,
            lilypond_version: version,
            head: head.into_iter().map(|(t, _)| t).collect(),
            streams: sorted_streams,
            measures: measures
                .into_iter()
                .map(|(label, bars)| Measure {
                    label,
                    bars: bars.into_iter().map(|(s, (b, _))| (s, b)).collect(),
                })
                .collect(),
            tail: tail.into_iter().map(|(t, _)| t).collect(),
        };
        Ok(Parsed {
            score,
            findings: std::mem::take(&mut self.findings),
            score_end: self.score_end,
            positions,
        })
    }

    /// If an assignment starts here, consumes `name =` and returns the name.
    fn assignment_name(&mut self) -> Option<String> {
        let t = self.cur()?;
        if t.kind == Kind::String && self.peek(1).is_some_and(|n| n.kind == Kind::Equals) {
            let name = unquote(&t.text);
            self.i += 2;
            if split_bar_name(&name).is_some() {
                self.location = name.clone();
                self.find("L1.syntax", format!("quoted bar variable name \"{name}\""));
            }
            return Some(name);
        }
        if t.kind != Kind::Word {
            return None;
        }
        // `name`, `rh.1`, `rh.x`: a word, then dotted parts of one word or number each.
        // LilyPond refuses a part that mixes them (`rh.12a = …`, `rh.x1 = …`).
        let mut j = 1;
        let mut name = t.text.clone();
        while let (Some(dot), Some(next)) = (self.peek(j), self.peek(j + 1)) {
            if dot.kind != Kind::Dot || dot.space || next.space {
                break;
            }
            name.push('.');
            name.push_str(&next.text);
            j += 2;
        }
        if !self.peek(j).is_some_and(|t| t.kind == Kind::Equals) {
            return None;
        }
        self.i += j + 1;
        Some(name)
    }

    /// A dotted assignment is a bar unless its value is a plain value or refers to bars.
    fn looks_like_bar_body(&self) -> bool {
        let Some(t) = self.cur() else {
            return false;
        };
        if is_arg(t) || t.kind == Kind::Number {
            return false;
        }
        let mut depth: i64 = 0;
        for (j, tk) in self.toks.iter().enumerate().skip(self.i) {
            if is_open(tk) {
                depth += 1;
            } else if is_close(tk) {
                depth -= 1;
                if depth <= 0 {
                    break;
                }
            } else if tk.kind == Kind::Reference && bar_ref(&tk.text).is_some() {
                return false;
            } else if depth == 0 && j > self.i && Mode::entered_by(&tk.text) != Some(Mode::Drum) {
                break;
            }
        }
        true
    }

    // ---- bars ----------------------------------------------------------------------------------------

    /// A bar, and in export mode the music of a text-only bar with its event log.
    ///
    /// What a bare duration or `q` repeats must be in the bar: LilyPond takes it from the
    /// music played before, which depends on where the bar is used. The export reading of a
    /// text-only bar takes it from the end of the same stream's previous bar (the bars of a
    /// stream played in the order they are written).
    #[allow(clippy::type_complexity)]
    fn bar_value(&mut self, stream: &str) -> R<(Bar, Option<(Vec<Item>, Vec<Option<usize>>)>)> {
        let mark = self.mark();
        let findings = self.findings.len();
        self.last_chord = None;
        self.last_note = None;
        let outside = self
            .export
            .as_ref()
            .and_then(|e| e.stream_repeats.get(stream).cloned())
            .unwrap_or_default();
        let result = self.bar_body();
        let mut after = Repeats {
            note: self.last_note.clone().or_else(|| outside.note.clone()),
            chord: self.last_chord.clone().or_else(|| outside.chord.clone()),
        };
        let result = match result {
            Ok(bar) => Ok((Bar::Structured(bar), None)),
            Err(Fail::Level3(reason)) => {
                let stopped = self.here();
                self.findings.truncate(findings);
                self.reset(&mark);
                let text_music = if self.export.is_some() {
                    self.text_bar_music(&outside).map(|(items, log, end)| {
                        after = end;
                        (items, log)
                    })
                } else {
                    None
                };
                let start = self.i;
                let end = self.skip_value();
                self.update_default_from(start..end);
                self.find_at("L3.text_only", reason.clone(), stopped);
                Ok((
                    Bar::TextOnly(TextOnlyBar {
                        comments: None,
                        trailing_comment: None,
                        text_only: True,
                        reason,
                        lily: join(&self.toks[start..end]),
                    }),
                    text_music,
                ))
            }
            Err(e) => Err(e),
        };
        if let Some(e) = &mut self.export {
            e.stream_repeats.insert(stream.to_string(), after);
        }
        result
    }

    /// Export mode: reads a text-only bar at the cursor as free-context music, a bare
    /// duration or `q` repeating `outside` until the bar has its own. Leaves every parser
    /// state as it was; `None` if that music does not cover exactly the bar's value, holds
    /// values the model cannot represent or repeats what is not there. Also returns what the
    /// bar's end leaves to repeat.
    #[allow(clippy::type_complexity)]
    fn text_bar_music(
        &mut self,
        outside: &Repeats,
    ) -> Option<(Vec<Item>, Vec<Option<usize>>, Repeats)> {
        let mark = self.mark();
        let end = {
            let end = self.skip_value();
            self.i = mark.i;
            end
        };
        let findings = self.findings.len();
        let unresolved = self.export.as_ref().map_or(0, |e| e.unresolved);
        let (note, chord, depth) = (self.last_note.take(), self.last_chord.take(), self.depth);
        self.last_note = outside.note.clone();
        self.last_chord = outside.chord.clone();
        self.octaves = None;
        let music = self.text_bar_items();
        let ok = music.is_ok()
            && self.i == end
            && self.poison == mark.poison
            && self.export.as_ref().map_or(0, |e| e.unresolved) == unresolved;
        let log = self.log[mark.log..].to_vec();
        let after = Repeats {
            note: self.last_note.take(),
            chord: self.last_chord.take(),
        };
        self.findings.truncate(findings);
        self.reset(&mark);
        (self.last_note, self.last_chord, self.depth) = (note, chord, depth);
        match music {
            Ok(items) if ok => Some((items, log, after)),
            _ => None,
        }
    }

    fn text_bar_items(&mut self) -> R<Vec<Item>> {
        match self.cur() {
            Some(t) if t.kind == Kind::BraceOpen => {
                self.i += 1;
                let items = self.items(Ctx::Free, closes_braces)?;
                self.take()?;
                Ok(items)
            }
            Some(_) => Ok(vec![self.free_value()?]),
            None => hard(Category::Malformed),
        }
    }

    fn bar_body(&mut self) -> R<StructuredBar> {
        let mut mode = None;
        if let Some(t) = self.cur() {
            if is_command(t, "drummode") || is_command(t, "drums") {
                if t.text == "\\drums" {
                    return Err(Fail::Level3("\\drums creates its own staff".to_string()));
                }
                self.i += 1;
                mode = Some(DrumMode);
            }
        }
        let items = match self.cur() {
            Some(t) if t.kind == Kind::BraceOpen => {
                self.i += 1;
                let items = self.items(Ctx::Bar, closes_braces)?;
                self.take()?;
                items
            }
            Some(t) if t.kind == Kind::SimOpen && !is_mode_sim(t) => {
                self.find(
                    "L1.syntax",
                    "bar body is << >> without surrounding braces".to_string(),
                );
                vec![self.sim(Ctx::Bar)?]
            }
            _ => return Err(Fail::Level3("bar value is not a { } block".to_string())),
        };
        Ok(StructuredBar {
            comments: None,
            trailing_comment: None,
            mode,
            items,
        })
    }

    /// Index after the value expression starting at the cursor (balanced brackets); moves
    /// the cursor there.
    fn skip_value(&mut self) -> usize {
        let mut depth: i64 = 0;
        let mut opened = false;
        let mut j = self.i;
        while j < self.n() {
            let tk = &self.toks[j];
            if is_open(tk) {
                depth += 1;
                opened = true;
            } else if is_close(tk) {
                depth -= 1;
                if depth <= 0 && opened {
                    j += 1;
                    // \alternative after a \repeat body belongs to the same value.
                    if self
                        .toks
                        .get(j)
                        .is_some_and(|t| is_command(t, "alternative"))
                    {
                        opened = false;
                        depth = 0;
                        continue;
                    }
                    break;
                }
            } else if depth == 0 && !opened && j > self.i && tk.nl && !is_arg(tk) {
                break;
            }
            j += 1;
        }
        self.i = j;
        j
    }

    /// Tracks LilyPond's lexical default duration through verbatim music: the length written
    /// after a note, rest or chord (not in figure or lyric music), and the digits after a bare
    /// word in note or drum music, which the parser reads as an event.
    fn update_default_from(&mut self, range: Range<usize>) {
        let toks = &self.toks[range];
        for k in 1..toks.len() {
            let (prev, tk) = (&toks[k - 1], &toks[k]);
            let written = tk.kind == Kind::Duration
                && !matches!(tk.mode, Mode::Figure | Mode::Lyric)
                && owns_length(prev);
            let after_word = is_integer(tk)
                && prev.kind == Kind::Word
                && (is_drum_head(prev) || is_pitch_head(prev));
            if !(written || after_word) {
                continue;
            }
            let base = parse_length(&tk.text);
            let mut k2 = k + 1;
            let mut dots = 0;
            while k2 < toks.len() && toks[k2].kind == Kind::Dot && !toks[k2].space {
                dots += 1;
                k2 += 1;
            }
            let scale = toks
                .get(k2)
                .filter(|t| t.kind == Kind::Scale)
                .map(|t| scale_of(&t.text));
            if let Some(base) = base {
                self.default_dur = RawDur { base, dots, scale };
            }
        }
    }

    // ---- head-token offsets --------------------------------------------------------------------------

    fn positions(
        &self,
        head: &[(Top, Span)],
        tail: &[(Top, Span)],
        measures: &Measures,
    ) -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for (part, items) in [("head", head), ("tail", tail)] {
            for (k, (top, span)) in items.iter().enumerate() {
                let events: Vec<(&Item, String)> = match top {
                    Top::Assign(TopAssign { value, .. }) | Top::Expr(TopExpr { value }) => {
                        vec![(value, format!("/{part}/{k}/value"))]
                    }
                    Top::Score(s) => s
                        .items
                        .iter()
                        .enumerate()
                        .filter_map(|(e, entry)| match entry {
                            ScoreEntry::Item(item) => {
                                Some((item, format!("/{part}/{k}/items/{e}")))
                            }
                            ScoreEntry::Block(_) => None,
                        })
                        .collect(),
                    Top::Comment(_) | Top::Block(_) => Vec::new(),
                };
                self.walk_span(events, span, &mut out);
            }
        }
        for (m, (_, bars)) in measures.iter().enumerate() {
            for (stream, (bar, span)) in bars {
                if let Bar::Structured(b) = bar {
                    let key = pointer_key(stream);
                    let events = b
                        .items
                        .iter()
                        .enumerate()
                        .map(|(k, item)| (item, format!("/measures/{m}/bars/{key}/items/{k}")));
                    self.walk_span(events, span, &mut out);
                }
            }
        }
        out.sort();
        out
    }

    fn walk_span<'x>(
        &self,
        events: impl IntoIterator<Item = (&'x Item, String)>,
        span: &Span,
        out: &mut Vec<(String, usize)>,
    ) {
        let mut entries = self.log[span.clone()].iter();
        for (item, ptr) in events {
            walk_item(item, ptr, &mut entries, out);
        }
        debug_assert!(entries.next().is_none(), "event log out of step");
    }
}

fn step_number(step: Step) -> i64 {
    match step {
        Step::C => 0,
        Step::D => 1,
        Step::E => 2,
        Step::F => 3,
        Step::G => 4,
        Step::A => 5,
        Step::B => 6,
    }
}

fn pointer_key(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// Visits events in creation order (a chord after its notes) and pairs each with its log
/// entry.
fn walk_item<'l>(
    item: &Item,
    ptr: String,
    log: &mut impl Iterator<Item = &'l Option<usize>>,
    out: &mut Vec<(String, usize)>,
) {
    fn own<'l>(
        ptr: String,
        log: &mut impl Iterator<Item = &'l Option<usize>>,
        out: &mut Vec<(String, usize)>,
    ) {
        if let Some(Some(pos)) = log.next() {
            out.push((ptr, *pos));
        }
    }
    match item {
        Item::Note(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_) => own(ptr, log, out),
        Item::Chord(c) => {
            for k in 0..c.notes.len() {
                own(format!("{ptr}/notes/{k}"), log, out);
            }
            own(ptr, log, out);
        }
        Item::Tuplet(t) => walk_items(&t.items, &ptr, log, out),
        Item::Grace(g) => walk_items(&g.items, &ptr, log, out),
        Item::Seq(g) | Item::Sim(g) => walk_items(&g.items, &ptr, log, out),
        Item::AfterGrace(a) => {
            walk_item(&a.main, format!("{ptr}/main"), log, out);
            walk_items(&a.items, &ptr, log, out);
        }
        Item::Repeat(r) => {
            walk_item(&r.music, format!("{ptr}/music"), log, out);
            if let Some(alts) = &r.alternatives {
                for (k, x) in alts.iter().enumerate() {
                    walk_item(x, format!("{ptr}/alternatives/{k}"), log, out);
                }
            }
        }
        Item::Context(c) => walk_item(&c.music, format!("{ptr}/music"), log, out),
        Item::Lyricsto(l) => walk_item(&l.music, format!("{ptr}/music"), log, out),
        Item::Addlyrics(a) => walk_item(&a.music, format!("{ptr}/music"), log, out),
        Item::Mode(m) => walk_item(&m.music, format!("{ptr}/music"), log, out),
        _ => {}
    }
}

fn walk_items<'l>(
    items: &[Item],
    ptr: &str,
    log: &mut impl Iterator<Item = &'l Option<usize>>,
    out: &mut Vec<(String, usize)>,
) {
    for (k, x) in items.iter().enumerate() {
        walk_item(x, format!("{ptr}/items/{k}"), log, out);
    }
}

// ---- free helpers ---------------------------------------------------------------------------------

/// A duration token's base, or `None`.
fn parse_length(text: &str) -> Option<RawBase> {
    if let Some(name) = text.strip_prefix('\\') {
        return match name {
            "breve" => Some(RawBase::Named(Base::Breve)),
            "longa" => Some(RawBase::Named(Base::Longa)),
            "maxima" => Some(RawBase::Named(Base::Maxima)),
            _ => None,
        };
    }
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match text.parse::<u32>() {
        Ok(v) if v >= 1 && v.is_power_of_two() => Some(RawBase::Num(v)),
        _ => None,
    }
}

/// `*n` or `*n/d`, unreduced.
fn scale_of(text: &str) -> RawScale {
    let body = text.trim_start_matches('*');
    let num = |s: &str| ascii_int(s).ok();
    match body.split_once('/') {
        Some((a, b)) => RawScale {
            n: num(a),
            d: num(b),
        },
        None => RawScale {
            n: num(body),
            d: Some(1),
        },
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The product in lowest terms. A zero denominator makes the source malformed.
fn mul_scale(a: RawScale, b: RawScale) -> R<RawScale> {
    if a.d == Some(0) || b.d == Some(0) {
        return hard(Category::Malformed);
    }
    if a.n == Some(0) || b.n == Some(0) {
        return Ok(RawScale {
            n: Some(0),
            d: Some(1),
        });
    }
    let (Some(an), Some(ad), Some(bn), Some(bd)) = (a.n, a.d, b.n, b.d) else {
        return Ok(RawScale { n: None, d: None });
    };
    let reduce = |n: u128, d: u128| {
        let g = gcd(n, d);
        (n / g, d / g)
    };
    let (an, ad) = reduce(an, ad);
    let (bn, bd) = reduce(bn, bd);
    let g1 = gcd(an, bd);
    let g2 = gcd(bn, ad);
    Ok(RawScale {
        n: (an / g1).checked_mul(bn / g2),
        d: (ad / g2).checked_mul(bd / g1),
    })
}

fn comment_item(t: &Token) -> Comment {
    Comment {
        text: comment_body(t),
        block: (t.kind == Kind::BlockComment).then_some(True),
        blank_after: None,
    }
}

/// Music that takes no time and holds no notes (a helper usable in bars).
fn is_zero_length(node: &Item) -> bool {
    match node {
        Item::Verbatim(v) => !matches!(v.kind.as_str(), "other" | "value" | "pitch_function"),
        Item::Seq(g) | Item::Sim(g) => !g.items.is_empty() && g.items.iter().all(is_zero_length),
        Item::Change(_)
        | Item::Command(_)
        | Item::Clef(_)
        | Item::Key(_)
        | Item::Time(_)
        | Item::Ottava(_)
        | Item::Barline(_)
        | Item::Mark(_)
        | Item::Tempo(_)
        | Item::Transposition(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_products_reduce_to_lowest_terms() {
        let s = |n, d| RawScale {
            n: Some(n),
            d: Some(d),
        };
        assert_eq!(mul_scale(s(4, 2), s(3, 9)).unwrap(), s(2, 3));
        assert_eq!(mul_scale(s(0, 5), s(3, 9)).unwrap(), s(0, 1));
        assert!(matches!(
            mul_scale(s(1, 0), s(1, 1)),
            Err(Fail::Hard(Category::Malformed))
        ));
    }
}
