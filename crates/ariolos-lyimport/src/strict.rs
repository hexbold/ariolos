//! The strict check: whether a text is strict Ariolos notation v1 (`docs/notation.md`). The
//! importer runs it on its result; `ariolos score check --ly` checks the text as written.
//!
//! Three layers, all of which must pass:
//! 1. The editor's parse (`parse_detailed`): its level-1 findings are errors under their own
//!    rule (`L1.duration`, `L1.q`, `L1.syntax`, `L1.absolute`); a text-only bar is
//!    `L3.text_only`, except a `\drummode` bar with voices that the engraver reads from the
//!    export parse (`drum_bar_readable`); a level-2 placeholder is `L2.verbatim` unless strict
//!    notation lists it as v1 or it is refused by name.
//! 2. The write-level checks, on the tokens (file order, comments, strings, bar grouping) and on
//!    the model (header, blocks, score, contexts, lyric lines, assemblies, repeats, bars, parts).
//!    Errors: `file.*`, `header.field`, `name.*`, `comment.place`, `string.newline`,
//!    `bar.*`, `asm.*`, `score_music`, `pickup`, `poly.count`, `part.with`, `inst.gm`,
//!    `L1.bar_length`, `L1.outside_bars`, `staff.context`, `staff.kind`, `staff.change`,
//!    `drummode`, `drums.voice`, `meaning.notation` (clef, key or ottava on a drum staff),
//!    `clef.unknown`, `clef.differs`, `key.differs`, `tempo.differs`, `repeat.kind`, `repeat.volta`,
//!    `repeat.alternative`, `repeat.bounds`, `repeat.tremolo`, `lyrics.form`, `lyrics.split`,
//!    `music.side`, `music.unattached`, `music.tie`, `music.spanner`, `set.midpiece`, and the
//!    forbidden spellings as `L1.syntax` (or `L1.absolute` for `\transposition`).
//!    Names come from closed lists bound to the engraver's tables (scripts, dynamics, clefs,
//!    modes, drums, post commands, layout commands; see [`BAR_COMMANDS`]): a command word,
//!    script, dynamic or post command in none of them is `music.unsupported` with the word as
//!    `what`, and so is every construct the front cannot draw that has no code of its own
//!    (`\longa`, `*n/d` on a note, a quarter tone, a key or `\time` the front does not read).
//!    A refused form, or a right name in the wrong place, carries a key of
//!    `report::FIX_KEYS` as `what` instead (`time:form`, `context:nested`, `markup:scheme`).
//!    Layout-only commands are refused. Warnings cover bar rests, part labels, the
//!    contrabass clef and lyric counts.
//! 3. Every accepted score must pass the engraver front without dropping music. A mismatch
//!    is an internal error. The one recoverable warning is a verse of a different length.
//!
//! Not checked (no table or no data for them): `%@` annotations (`ann.*`), ranges,
//! `piano.*`, `inst.identity`, `music.hairpin`.
//!
//! Every issue carries a fixed code, its place (`stream.label`, an assembly or variable name)
//! when that is an identifier, and the 1-based line of the place in the text.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::NonZeroU32;
use std::ops::Range;
use std::rc::Rc;

use ariolos_lex::{Kind, Token};
use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{DirKind, EvKind, Mark, Pedal, PedalAction, Side};
use ariolos_score::frac::Frac;
use ariolos_score::model::{
    self as m, Bar, BlockItem, ContextKeyword, Item, Post, ScoreEntry, ScoreHead, Top, TopHead,
};
use ariolos_score::parser::{ExportParsed, Parsed};
use ariolos_score::vocab::{dur_value, finger_post, is_finger_function, item_length, pitch_name};
use ariolos_score::Unsupported;

use crate::explain::{self, Unshown};
use crate::ir::LineIndex;
use crate::read::is_command;
use crate::report::Issue;

/// The outcome of the strict check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    /// Write-level errors: the text is not strict v1.
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    /// Our engraver draws the text.
    pub engravable: bool,
}

/// Checks `text`, of which `parsed` is the editor's parse (`parse_detailed(text)`).
pub fn check(text: &str, parsed: &Parsed) -> Verdict {
    let mut c = Checker::new(text, parsed);
    c.tokens();
    c.findings();
    c.model();
    c.timeline();
    if c.errors.is_empty() {
        c.check_front();
    }
    c.follow_ups();
    c.finish()
}

/// The source-order issues of `text` alone (`file.order`, `bar.grouping`): what printing the
/// model changes although the model stays the same, so a transform that relies on the printer
/// to reorder must report it (else the unchanged input is returned and refused).
pub fn order_issues(text: &str, parsed: &Parsed) -> Vec<Issue> {
    let mut c = Checker::new(text, parsed);
    c.tokens();
    c.finish()
        .errors
        .into_iter()
        .filter(|i| matches!(i.code.as_str(), "file.order" | "bar.grouping"))
        .collect()
}

/// The check of a text as written (for `ariolos score check --ly`): the guard's refusals are
/// errors too. `Err` when the editor's parser refuses the text.
pub fn check_source(text: &str) -> Result<Verdict, Unsupported> {
    let parsed = ariolos_score::parse_detailed(text)?;
    let guard = crate::guard::issues(text);
    let mut verdict = check(text, &parsed);
    if !guard.is_empty() {
        let mut errors = guard;
        errors.append(&mut verdict.errors);
        verdict.errors = errors;
        verdict.engravable = false;
    }
    Ok(verdict)
}

// ---- tables ------------------------------------------------------------------------------------

/// What may follow the step letter in a word the parser reads as an english note name:
/// nothing, a flat (`f`, `ff`), a sharp (`s`, `ss`, `x`), a quarter tone (`qf`, `qs`, `tqf`,
/// `tqs`), or the alteration spelled out without a hyphen (`csharp`; LilyPond 2.26 writes
/// `c-sharp`, which is no name a variable can have).
const ENGLISH_SUFFIXES: &[&str] = &[
    "",
    "f",
    "ff",
    "s",
    "ss",
    "x",
    "qf",
    "qs",
    "tqf",
    "tqs",
    "flat",
    "flatflat",
    "sharp",
    "sharpsharp",
];

/// A word LilyPond's lexer reads as a note, rest, spacer or chord repeat in english (`a`,
/// `es`, `bf`, `r`, `R`, `s`, `q`): a variable or stream named so does not compile
/// (`s = { }` is a syntax error), so no name may be one.
pub(crate) fn note_word(name: &str) -> bool {
    if matches!(name, "r" | "R" | "s" | "q") {
        return true;
    }
    let mut chars = name.chars();
    chars.next().is_some_and(|step| {
        ('a'..='g').contains(&step) && ENGLISH_SUFFIXES.contains(&chars.as_str())
    })
}

/// Variable names LilyPond refuses (its lexer keywords, checked with LilyPond 2.26.0). Music
/// functions such as `\time` or `\relative` are legal names.
pub(crate) const KEYWORDS: &[&str] = &[
    "accepts",
    "addlyrics",
    "alias",
    "alternative",
    "book",
    "bookpart",
    "change",
    "chordmode",
    "chords",
    "consists",
    "context",
    "default",
    "denies",
    "description",
    "drummode",
    "drums",
    "figuremode",
    "figures",
    "header",
    "include",
    "layout",
    "lyricmode",
    "lyrics",
    "lyricsto",
    "markup",
    "markuplist",
    "midi",
    "name",
    "new",
    "notemode",
    "override",
    "paper",
    "remove",
    "repeat",
    "rest",
    "revert",
    "score",
    "sequential",
    "set",
    "simultaneous",
    "tempo",
    "type",
    "unset",
    "version",
    "with",
];

/// `\header` fields of strict notation, besides `tagline`.
const HEADER_FIELDS: &[&str] = &[
    "title",
    "subtitle",
    "subsubtitle",
    "composer",
    "arranger",
    "poet",
    "opus",
    "piece",
    "meter",
    "dedication",
    "copyright",
];

// ---- closed lists ------------------------------------------------------------------------------
//
// The gate accepts a name only from a closed list, and each list equals what the Ariolos
// engraver's front draws: `tests/lists.rs` binds them to the engraver's exported tables, so an
// engraver change that adds a name fails there until the gate lists it too.

/// The clefs the front reads under the names strict notation writes (`ariolos_engrave::
/// clef_names()` without [`CLEF_SPELLINGS`]), unquoted.
pub const ENGRAVED_CLEFS: &[&str] = &[
    "alto",
    "baritone",
    "bass",
    "bass^8",
    "bass_8",
    "french",
    "mezzosoprano",
    "percussion",
    "soprano",
    "subbass",
    "tenor",
    "treble",
    "treble^8",
    "treble_8",
    "varbaritone",
];
/// LilyPond's other spellings of the engraved clefs, which the front reads too and strict
/// notation does not write (the importer rewrites them).
pub const CLEF_SPELLINGS: &[&str] = &["C", "F", "F_8", "G", "G2", "G_8", "violin"];
/// The `\key` modes the front reads (`ariolos_engrave::mode_names()`).
pub const V1_MODES: &[&str] = &[
    "aeolian",
    "dorian",
    "ionian",
    "locrian",
    "lydian",
    "major",
    "minor",
    "mixolydian",
    "phrygian",
];
/// The dynamics the front draws that are LilyPond dynamics (`ariolos_engrave::dynamic_names()`
/// without [`GLYPH_ONLY_DYNAMICS`]).
pub const V1_DYNAMICS: &[&str] = &[
    "f", "ff", "fff", "ffff", "fffff", "fp", "fz", "mf", "mp", "n", "p", "pp", "ppp", "pppp",
    "ppppp", "rfz", "sf", "sff", "sfp", "sfz", "sp", "spp",
];
/// Dynamics the front has a glyph for that LilyPond does not define (2.26,
/// `ly/dynamic-scripts-init.ly`): no strict text can write them.
pub const GLYPH_ONLY_DYNAMICS: &[&str] = &["pf", "rf", "sffz", "sfpp", "sfzp"];
/// The scripts the front draws (`ariolos_engrave::script_names()`).
pub const V1_ARTICULATIONS: &[&str] = &[
    "accent",
    "coda",
    "downbow",
    "downmordent",
    "downprall",
    "espressivo",
    "fermata",
    "flageolet",
    "halfopen",
    "haydnturn",
    "henzelongfermata",
    "henzeshortfermata",
    "lineprall",
    "longfermata",
    "marcato",
    "mordent",
    "open",
    "portato",
    "prall",
    "pralldown",
    "prallmordent",
    "prallprall",
    "prallup",
    "reverseturn",
    "segno",
    "shortfermata",
    "slashturn",
    "snappizzicato",
    "staccatissimo",
    "staccato",
    "stopped",
    "tenuto",
    "thumb",
    "trill",
    "turn",
    "upbow",
    "upmordent",
    "upprall",
    "varcoda",
    "verylongfermata",
    "veryshortfermata",
];
/// The post-event commands other than scripts that the front turns into a mark.
pub const V1_POST_COMMANDS: &[&str] = &[
    "arpeggio",
    "cresc",
    "decresc",
    "dim",
    "glissando",
    "laissezVibrer",
    "noBeam",
    "repeatTie",
    "startTrillSpan",
    "stopTrillSpan",
    "sustainOff",
    "sustainOn",
];
/// The commands the front skips as layout only (`ariolos_engrave::layout_names()`): an error
/// `layout.lilypond`, except the page breaks (`file.forbidden`).
/// `\voiceOne` … `\voiceFour` are voice roles in an assembly head.
pub const LAYOUT_COMMANDS: &[&str] = &[
    "break",
    "compressEmptyMeasures",
    "defaultTimeSignature",
    "dotsDown",
    "dotsNeutral",
    "dotsUp",
    "dynamicDown",
    "dynamicNeutral",
    "dynamicUp",
    "expandEmptyMeasures",
    "hideStaffSwitch",
    "huge",
    "large",
    "markLengthOff",
    "markLengthOn",
    "mergeDifferentlyDottedOff",
    "mergeDifferentlyDottedOn",
    "mergeDifferentlyHeadedOff",
    "mergeDifferentlyHeadedOn",
    "noBreak",
    "noPageBreak",
    "normalsize",
    "numericTimeSignature",
    "oneVoice",
    "pageBreak",
    "phrasingSlurDown",
    "phrasingSlurNeutral",
    "phrasingSlurUp",
    "pointAndClickOff",
    "pointAndClickOn",
    "shiftOff",
    "shiftOn",
    "shiftOnn",
    "shiftOnnn",
    "showStaffSwitch",
    "slurDown",
    "slurNeutral",
    "slurUp",
    "small",
    "stemDown",
    "stemNeutral",
    "stemUp",
    "teeny",
    "textLengthOff",
    "textLengthOn",
    "textSpannerDown",
    "textSpannerNeutral",
    "textSpannerUp",
    "tieDown",
    "tieNeutral",
    "tieUp",
    "tiny",
    "tupletDown",
    "tupletNeutral",
    "tupletUp",
    "voiceFour",
    "voiceOne",
    "voiceThree",
    "voiceTwo",
];
/// The command words strict notation writes in a bar or an assembly (the voice roles only in
/// an assembly head; the bar marks `\textMark`, `\textEndMark`, `\jump`, `\fine`,
/// `\segnoMark` and `\codaMark` only between bar references, [`Checker::bar_marks`]). Each is
/// typed by the parser or read as a bar mark, so none reaches [`Checker::command`], but
/// `\breathe` and `\caesura`, which the bar walk checks for their place
/// ([`Checker::breath`]), and a bar mark inside a bar; any other command word is
/// `music.unsupported` or `layout.lilypond`.
pub const BAR_COMMANDS: &[&str] = &[
    "acciaccatura",
    "alternative",
    "appoggiatura",
    "autoBeamOff",
    "autoBeamOn",
    "bar",
    "breathe",
    "caesura",
    "clef",
    "codaMark",
    "fine",
    "grace",
    "jump",
    "key",
    "mark",
    "ottava",
    "partial",
    "repeat",
    "sectionLabel",
    "segnoMark",
    "tempo",
    "textEndMark",
    "textMark",
    "time",
    "tuplet",
    "voiceFour",
    "voiceOne",
    "voiceThree",
    "voiceTwo",
];
const V1_BARLINES: &[&str] = &["||", "|."];
/// `\with` properties of a part.
const WITH_PROPERTIES: &[&str] = &["instrumentName", "shortInstrumentName", "midiInstrument"];
/// The contexts the front draws (`front.rs context`, `staff_music`, `lyrics_context`); any
/// other is `staff.context`, or `staff.kind` for the staves of [`OTHER_STAVES`].
const DRAWN_CONTEXTS: &[&str] = &[
    "ChoirStaff",
    "DrumStaff",
    "GrandStaff",
    "Lyrics",
    "PianoStaff",
    "Staff",
    "StaffGroup",
    "Voice",
];

fn voice_role(name: &str) -> bool {
    matches!(name, "voiceOne" | "voiceTwo" | "voiceThree" | "voiceFour")
}

/// A command inside a verse: `Ok` with its setting key (`\set stanza = "1."` with a plain
/// string, `\set ignoreMelismata = ##t`/`##f` or `\unset ignoreMelismata`), else
/// `Err` with what `lyrics.form` names: the property of another
/// `\set` or `\unset`, `lyrics:stanza` for a verse number that is no plain string, or the
/// command word (`\skip`, `\markup`).
fn lyric_command(lily: &str) -> Result<&'static str, String> {
    let tokens: Vec<_> = ariolos_lex::tokenize(lily)
        .into_iter()
        .filter(|token| !token.kind.is_comment())
        .collect();
    let words: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
    let property = |w: &str| w.strip_prefix("Lyrics.").unwrap_or(w).to_string();
    if words.first() == Some(&r"\set") {
        let eq = words
            .iter()
            .position(|word| *word == "=")
            .unwrap_or(words.len());
        let name = property(&words[1..eq].join(""));
        let value = words.get(eq + 1..).unwrap_or(&[]);
        return match name.as_str() {
            "stanza" if value.len() == 1 && unquote_plain(value[0]).is_some() => Ok(r"\set:stanza"),
            "stanza" => Err("lyrics:stanza".to_string()),
            "ignoreMelismata" if matches!(value, ["##t" | "##f"]) => Ok(r"\set:ignoreMelismata"),
            "ignoreMelismata" => Err("lyrics:ignore-melismata".to_string()),
            other => Err(other.to_string()),
        };
    }
    match words.as_slice() {
        ["\\unset", rest @ ..] if property(&rest.join("")) == "ignoreMelismata" => {
            Ok(r"\set:ignoreMelismata")
        }
        ["\\set" | "\\unset", p, ..] => Err(property(p)),
        ["|"] => Err("lyrics:barcheck".to_string()),
        [first, ..] => Err(first
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '\\'))
            .next()
            .unwrap_or("")
            .to_string()),
        [] => Err(String::new()),
    }
}

/// `\time` as the front reads it (`front.rs time_sig`): a numerator from 1 to 256 over a power
/// of two up to 128, and groups (`2,2,3`) of positive numbers adding up to the numerator.
fn time_readable(groups: &str, frac: &str) -> bool {
    let Some((num, den)) = frac.split_once('/') else {
        return false;
    };
    let (Ok(num), Ok(den)) = (num.parse::<u32>(), den.parse::<u32>()) else {
        return false;
    };
    if !(1..=256).contains(&num) || !(1..=128).contains(&den) || !den.is_power_of_two() {
        return false;
    }
    if groups.is_empty() {
        return true;
    }
    let parts: Option<Vec<u32>> = groups
        .split(',')
        .map(|g| g.trim().parse::<u32>().ok().filter(|&x| x > 0))
        .collect();
    parts.is_some_and(|p| p.iter().sum::<u32>() == num)
}

/// A typed or placeholder `\time` the front reads: `\time 3/4`, `\time 2,2,3 7/8`.
fn time_item_readable(it: &Item) -> bool {
    match it {
        Item::Time(t) => time_readable("", &t.value),
        Item::Verbatim(v) => {
            let body = v.lily.trim().strip_prefix("\\time").unwrap_or("").trim();
            match body.split_whitespace().collect::<Vec<_>>().as_slice() {
                [groups, frac] => time_readable(groups, frac),
                [frac] => time_readable("", frac),
                _ => false,
            }
        }
        _ => true,
    }
}

/// A note's pitch as `what`: the english note name without octave (`cqs`, `bf`).
fn pitch_what(p: &m::Pitch) -> String {
    pitch_name(p.step, p.alter)
}

/// A duration factor as written (`*3/2`, `*2`).
fn factor_what(scale: [std::num::NonZeroU32; 2]) -> String {
    match scale {
        [n, d] if d.get() == 1 => format!("*{n}"),
        [n, d] => format!("*{n}/{d}"),
    }
}

/// The command words of a markup body (`\italic`, `\bold`, ...), strings skipped.
fn markup_commands(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            b'\\' => {
                let end = body[i + 1..]
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .map_or(body.len(), |k| i + 1 + k);
                out.push(&body[i..end]);
                i = end.max(i + 1);
            }
            _ => i += 1,
        }
    }
    out
}

/// The quoted strings of a markup body, without their quotes.
fn markup_strings(body: &str) -> Vec<&str> {
    body.split('"').skip(1).step_by(2).collect()
}

fn ascii_letters(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic())
}

/// The name of an engraved clef written without quotes after `\clef` (`treble_8`,
/// `bass^8`): a word and the tokens glued to it. LilyPond reads the same clef, but the
/// notation writes names with `_` or `^` as strings. Other names are left to `clef.unknown`
/// on the parsed clef.
fn unquoted_clef(after: &[Token]) -> Option<String> {
    let first = after.first().filter(|t| t.kind == Kind::Word)?;
    let glued = after[1..]
        .iter()
        .take_while(|t| !t.space && !t.kind.is_comment());
    let name: String = std::iter::once(first)
        .chain(glued)
        .map(|t| t.text.as_str())
        .collect();
    (name.len() > first.text.len() && ENGRAVED_CLEFS.contains(&name.as_str())).then_some(name)
}

/// A bar label as strict notation writes it: a decimal number without leading zeros.
fn label_value(label: &str) -> Option<u64> {
    let decimal = !label.is_empty()
        && label.bytes().all(|b| b.is_ascii_digit())
        && (label == "0" || !label.starts_with('0'));
    decimal.then(|| label.parse().ok()).flatten()
}

/// A plain one-line string value (`"Violin"`), as `\header` and `\with` store it.
fn plain_string(value: &str) -> bool {
    let v = value.trim();
    v.len() >= 2 && v.starts_with('"') && v.ends_with('"') && !v.contains('\n')
}

/// A quoted syllable's text as the front reads it (`front.rs unquote`): escapes resolved,
/// `None` when it is no plain string.
fn unquote_plain(value: &str) -> Option<String> {
    let inner = value.trim().strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?),
            '"' => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

fn non_comment(items: &[Item]) -> Vec<&Item> {
    items
        .iter()
        .filter(|i| !matches!(i, Item::Comment(_)))
        .collect()
}

/// `{ x }` and `<< x >>` to `x`, as the front reads a context's music (`front.rs
/// unwrap_single`).
fn unwrap_one(it: &Item) -> &Item {
    match it {
        Item::Seq(g) | Item::Sim(g) => match non_comment(&g.items).as_slice() {
            [x] => unwrap_one(x),
            _ => it,
        },
        _ => it,
    }
}

/// `\key c \freygish`: the lexer reads only the nine modes of LilyPond (`key_modes.txt`, the
/// modes of [`V1_MODES`]), so a `\key` with another mode word is left as three items: a
/// placeholder `\key`, its tonic as a note without duration and the mode as a reference. The
/// tonic of each such key in `items`.
fn broken_keys(items: &[Item]) -> Vec<&Item> {
    items
        .windows(3)
        .filter_map(|w| match w {
            [Item::Verbatim(v), tonic @ Item::Note(n), Item::Ref(_)]
                if v.kind == "other" && v.lily.trim() == "\\key" && n.pitch.is_some() =>
            {
                Some(tonic)
            }
            _ => None,
        })
        .collect()
}

/// While [`Checker::lyric_places`] walks `\score`: the staves so far and the named voices with
/// their staff, in order.
#[derive(Debug, Default)]
struct LyricWalk {
    staves: usize,
    voices: Vec<(String, usize)>,
}

fn unquoted(value: &str) -> String {
    let v = value.trim();
    v.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(v)
        .to_string()
}

/// "cresc." or "dim." written as text instead of `\cresc` / `\dim` (forbidden).
fn spelled_hairpin_text(text: &str) -> bool {
    let t = text.trim().trim_matches('"').trim().to_lowercase();
    ["cresc", "decresc", "dim", "crescendo", "diminuendo"]
        .iter()
        .any(|w| t == *w || t == format!("{w}."))
}

/// The markup of a post-event: v1 (the styled text the front reads, see [`styled_runs`]), or
/// forbidden: the first markup command outside that grammar (`\small`, `\column`), Scheme in
/// a word, "cresc." as text, or any other form (`markup:runs`).
fn markup_tier(lily: &str) -> Tier<'_> {
    let body = lily.trim().strip_prefix("\\markup").unwrap_or("").trim();
    // A command outside the styled-text grammar (`\bold`, `\italic`, `\line`) is refused by name.
    let other = markup_commands(body)
        .into_iter()
        .find(|c| !matches!(*c, "\\bold" | "\\italic" | "\\line"));
    if let Some(c) = other {
        return Tier::Forbidden(c);
    }
    let Some(tokens) = markup_tokens(body) else {
        return Tier::Forbidden("markup:runs");
    };
    // A bare word with `#` or `$` is Scheme to LilyPond (`#"x"`, `No. #1`, `F# major`).
    if tokens.contains(&MarkupToken::Scheme) {
        return Tier::Forbidden("markup:scheme");
    }
    let spelled = markup_strings(body).into_iter().any(spelled_hairpin_text);
    match styled_runs(&tokens) {
        Some(runs) => {
            let joined = runs.join(" ");
            if spelled
                || spelled_hairpin_text(&joined)
                || runs.iter().any(|r| spelled_hairpin_text(r))
            {
                Tier::Forbidden("text:cresc")
            } else {
                Tier::V1
            }
        }
        None if spelled => Tier::Forbidden("text:cresc"),
        None => Tier::Forbidden("markup:runs"),
    }
}

/// A token of a markup body as the front reads it (`front.rs markup_tokens`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum MarkupToken<'a> {
    Open,
    Close,
    Command(&'a str),
    /// A quoted string (escapes resolved) or a bare word.
    Text(String),
    /// A bare word with `#` or `$`: Scheme to LilyPond (`#"x"` sets x, `No. #1` and `$x` do
    /// not compile), so strict notation writes such text as a quoted string.
    Scheme,
}

fn markup_tokens(body: &str) -> Option<Vec<MarkupToken<'_>>> {
    let mut out = Vec::new();
    let mut rest = body;
    loop {
        rest = rest.trim_start();
        let Some(c) = rest.chars().next() else {
            return Some(out);
        };
        match c {
            '{' => {
                out.push(MarkupToken::Open);
                rest = &rest[1..];
            }
            '}' => {
                out.push(MarkupToken::Close);
                rest = &rest[1..];
            }
            '"' => {
                let mut text = String::new();
                let mut chars = rest[1..].char_indices();
                let end = loop {
                    match chars.next()? {
                        (i, '"') => break i + 2,
                        (_, '\\') => text.push(chars.next()?.1),
                        (_, c) => text.push(c),
                    }
                };
                out.push(MarkupToken::Text(text));
                rest = &rest[end..];
            }
            '\\' => {
                let len = rest[1..]
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .map_or(rest.len(), |k| k + 1);
                out.push(MarkupToken::Command(&rest[1..len]));
                rest = &rest[len..];
            }
            _ => {
                let len = rest
                    .find(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '"' | '\\'))
                    .unwrap_or(rest.len());
                let word = &rest[..len];
                out.push(if word.contains(['#', '$']) {
                    MarkupToken::Scheme
                } else {
                    MarkupToken::Text(word.to_string())
                });
                rest = &rest[len..];
            }
        }
    }
}

/// The texts of the runs of a markup body as the front reads it (`front.rs markup_text`): one
/// item, or one braced group of items. An item is a quoted string or a bare word, a braced group
/// of items, `\line { … }`, or `\italic` or `\bold` before an item, which styles that item
/// only; neighbouring items of one style join into one run with a space (`{ \italic "a" "b" }`
/// is two runs, "a" italic and "b" upright, as LilyPond sets it). `None` for any other form: a
/// style or `\line` with nothing to apply to, a stray brace, an empty text.
fn styled_runs(tokens: &[MarkupToken<'_>]) -> Option<Vec<String>> {
    /// One item from `tokens[i]` in style (bold, italic); its words go to `words`. The index
    /// after it.
    fn item(
        tokens: &[MarkupToken<'_>],
        i: usize,
        style: (bool, bool),
        words: &mut Vec<(String, (bool, bool))>,
    ) -> Option<usize> {
        match tokens.get(i)? {
            MarkupToken::Text(w) => {
                words.push((w.clone(), style));
                Some(i + 1)
            }
            MarkupToken::Open => {
                let mut j = i + 1;
                while *tokens.get(j)? != MarkupToken::Close {
                    j = item(tokens, j, style, words)?;
                }
                Some(j + 1)
            }
            MarkupToken::Command("line") if tokens.get(i + 1) == Some(&MarkupToken::Open) => {
                item(tokens, i + 1, style, words)
            }
            MarkupToken::Command("italic") => item(tokens, i + 1, (style.0, true), words),
            MarkupToken::Command("bold") => item(tokens, i + 1, (true, style.1), words),
            _ => None,
        }
    }
    let mut words = Vec::new();
    let end = item(tokens, 0, (false, false), &mut words)?;
    // An empty string is no item (`front.rs markup_text`).
    words.retain(|(w, _)| !w.trim().is_empty());
    if end != tokens.len() || words.is_empty() {
        return None;
    }
    let mut runs: Vec<(String, (bool, bool))> = Vec::new();
    for (w, style) in words {
        match runs.last_mut() {
            Some((text, s)) if *s == style => {
                text.push(' ');
                text.push_str(&w);
            }
            _ => runs.push((w, style)),
        }
    }
    Some(runs.into_iter().map(|(text, _)| text).collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tier<'a> {
    V1,
    /// `L1.syntax` with its `what`: the markup command that cannot hold (`\small`), or a key
    /// of `report::FIX_KEYS` for a form (`markup:runs`, `markup:scheme`, `text:cresc`).
    Forbidden(&'a str),
}

// ---- the checker ---------------------------------------------------------------------------------

/// A top-level variable of the model, by what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VarKind {
    Lyrics,
    Assembly,
    Other,
}

/// What `\score` shows of an assembly.
#[derive(Debug, Clone, Default)]
struct Shown {
    drum: bool,
    pedal: bool,
    timpani: bool,
    /// The part's `midiInstrument`.
    midi: Option<String>,
    /// The staff that shows it, numbered in `\score` order.
    staff: Option<usize>,
}

struct Checker<'a> {
    text: &'a str,
    parsed: &'a Parsed,
    score: &'a m::Score,
    lines: LineIndex,
    /// Line of each top-level definition: `stream.label` for bar variables, else the name.
    defs: HashMap<String, u32>,
    vars: BTreeMap<&'a str, (VarKind, &'a Item)>,
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
    seen: HashSet<(String, Option<String>, Option<String>, bool)>,
    /// While walking `\score`: the `midiInstrument` of the part being walked.
    part_midi: Option<String>,
    /// While walking `\score`: the staves met so far, and the assemblies shown so far.
    staves: usize,
    shown_once: HashSet<String>,
    /// The export parse, which reads the drum bars with voices (text-only in the model); made
    /// only when the text has such bars.
    export: Option<Option<ExportParsed>>,
    toks: Rc<Vec<Token>>,
    /// The definitions of the text as its tokens show them, also those the parser did not
    /// read: name and first token.
    names: Vec<(String, usize)>,
    /// The first place of each name in `names`.
    name_index: HashMap<String, usize>,
    /// The line of the first `\name` of each reference.
    refs: HashMap<String, u32>,
    /// A verse shown in `\score` and defined nowhere.
    no_verse: Option<String>,
    /// The names of definitions with a mistake before their `=`, with their lines.
    misnamed: Vec<(String, u32)>,
    /// A definition a `}` closes too early, with the line of that `}`.
    closed_early: Option<(String, u32)>,
    /// The line of a `score { … }` or `\Score { … }`.
    no_score: Option<u32>,
    /// Per staff, numbered as [`Shown::staff`]: its name (`\new Staff = "upper"`) and whether it
    /// is a drum staff.
    staff_names: Vec<(Option<String>, bool)>,
    /// The staves of each `PianoStaff` or `GrandStaff`.
    keyboards: Vec<Range<usize>>,
}

impl<'a> Checker<'a> {
    fn new(text: &'a str, parsed: &'a Parsed) -> Checker<'a> {
        let score = &parsed.score;
        let mut vars = BTreeMap::new();
        for top in score.head.iter().chain(&score.tail) {
            if let Top::Assign(a) = top {
                vars.insert(a.name.as_str(), (var_kind(&a.value), &a.value));
            }
        }
        let lines = LineIndex::new(text);
        let toks = ariolos_lex::tokenize(text);
        let names = explain::definitions(&toks);
        let mut refs = HashMap::new();
        for t in toks.iter().filter(|t| t.kind == Kind::Reference) {
            refs.entry(t.name().to_string())
                .or_insert_with(|| lines.line(t.start));
        }
        Checker {
            text,
            parsed,
            score,
            name_index: names
                .iter()
                .enumerate()
                .rev()
                .map(|(i, (n, _))| (n.clone(), i))
                .collect(),
            names,
            toks: Rc::new(toks),
            refs,
            no_verse: None,
            misnamed: Vec::new(),
            closed_early: None,
            no_score: None,
            staff_names: Vec::new(),
            keyboards: Vec::new(),
            lines,
            defs: HashMap::new(),
            vars,
            errors: Vec::new(),
            warnings: Vec::new(),
            seen: HashSet::new(),
            part_midi: None,
            staves: 0,
            shown_once: HashSet::new(),
            export: None,
        }
    }

    /// The tokens of the definition `name`, up to the next definition or `\score`.
    fn span(&self, name: &str) -> Range<usize> {
        let Some(&i) = self.name_index.get(name) else {
            return 0..0;
        };
        let from = self.names[i].1;
        let next = self.names.get(i + 1).map_or(self.toks.len(), |n| n.1);
        let score = self.toks[from..next]
            .iter()
            .position(|t| t.nl && t.text == r"\score");
        from..score.map_or(next, |k| from + k)
    }

    /// The line of the first token `word` in the definition `name`.
    fn word_line(&self, name: &str, word: &str) -> Option<u32> {
        let found = self.toks[self.span(name)].iter().find(|t| t.text == word)?;
        Some(self.lines.line(found.start))
    }

    /// The name written where `\name` stands with digits glued to it, which the reference does
    /// not take (`\violin1`).
    fn with_digits(&self, name: &str) -> Option<String> {
        let mut pairs = self.toks.windows(2);
        let pair = pairs.find(|w| w[0].kind == Kind::Reference && w[0].name() == name)?;
        let digits: String = pair[1]
            .text
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        (!pair[1].space && !digits.is_empty()).then(|| format!("{name}{digits}"))
    }

    /// Whether `stream` has drum bars.
    fn drum_stream(&self, stream: &str) -> bool {
        self.score
            .measures
            .iter()
            .filter_map(|m| m.bars.get(stream))
            .any(|b| match b {
                Bar::Structured(b) => b.mode.is_some(),
                Bar::TextOnly(c) => c.lily.trim_start().starts_with("\\drummode"),
            })
    }

    /// Whether the assembly `name` holds a `\key` with an unknown mode ([`broken_keys`]).
    fn broken_key_in(&self, name: &str) -> bool {
        matches!(self.vars.get(name), Some((VarKind::Assembly, Item::Seq(g))) if !broken_keys(&g.items).is_empty())
    }

    /// The music of the text-only drum bar `stream.label` as the front reads it (the items of
    /// its one `\drummode { … }` in the export parse), when the front can read it.
    fn drum_bar_music(&mut self, stream: &str, label: &str) -> Option<Vec<Item>> {
        let text = self.text;
        let export = self
            .export
            .get_or_insert_with(|| ariolos_score::parse_export(text).ok())
            .as_ref()?;
        let c = export.text_bars.iter().find(|c| {
            c.stream == stream
                && export
                    .parsed
                    .score
                    .measures
                    .get(c.measure)
                    .is_some_and(|m| m.label == label)
        })?;
        let [Item::Mode(md)] = non_comment(&c.items).as_slice() else {
            return None;
        };
        match md.music.as_ref() {
            Item::Seq(g) => Some(g.items.clone()),
            _ => None,
        }
    }

    fn push(&mut self, warning: bool, code: &str, at: Option<&str>, line: Option<u32>) {
        self.push_what(warning, code, None, at, line);
    }

    fn push_what(
        &mut self,
        warning: bool,
        code: &str,
        what: Option<&str>,
        at: Option<&str>,
        line: Option<u32>,
    ) {
        let key = (
            code.to_string(),
            at.map(str::to_string),
            what.map(str::to_string),
            warning,
        );
        if line.is_none() && !self.seen.insert(key) {
            return;
        }
        let mut issue = Issue::new(code);
        if let Some(at) = at {
            issue = issue.at(at);
        }
        if let Some(what) = what {
            issue = issue.what(what);
        }
        let line = line.or_else(|| {
            let at = at?;
            let def = at.split(':').next().unwrap_or(at);
            self.defs.get(def).copied()
        });
        if let Some(line) = line {
            issue = issue.line(line);
        }
        if warning {
            self.warnings.push(issue);
        } else {
            self.errors.push(issue);
        }
    }

    fn error(&mut self, code: &str, at: Option<&str>) {
        self.push(false, code, at, None);
    }

    /// An error with a message of its own ([`crate::explain`]), once per code and place.
    fn tell(&mut self, code: &str, at: Option<&str>, line: Option<u32>, detail: Option<String>) {
        self.tell_what(code, None, at, line, detail);
    }

    /// [`Checker::tell`] with the refused token `what`.
    fn tell_what(
        &mut self,
        code: &str,
        what: Option<&str>,
        at: Option<&str>,
        line: Option<u32>,
        detail: Option<String>,
    ) {
        let before = self.errors.len();
        self.push_what(false, code, what, at, None);
        if self.errors.len() == before {
            return;
        }
        if let Some(issue) = self.errors.last_mut() {
            issue.line = line.or(issue.line);
            issue.detail = detail;
        }
    }

    /// The bar `at`, whose reading note by note stopped for `reason`.
    fn text_only(&mut self, toks: &[Token], at: &str, reason: &str) {
        // A text without its second quote takes the rest of the bar with it.
        let quote = self.toks[self.span(at)]
            .iter()
            .find(|t| odd_quote(t))
            .map(|t| (self.lines.line(t.start), t.kind));
        if let Some((line, kind)) = quote {
            let detail = match kind {
                Kind::Reference => explain::ESCAPED_QUOTE,
                _ => explain::ODD_QUOTE,
            };
            return self.tell(
                "L3.text_only",
                Some(at),
                Some(line),
                Some(detail.to_string()),
            );
        }
        let stopped = self
            .parsed
            .findings
            .iter()
            .find(|f| f.rule == "L3.text_only" && f.location == at)
            .and_then(|f| explain::token_at(toks, f.offset?));
        let Some(k) = stopped else {
            return self.error("L3.text_only", Some(at));
        };
        let vars = &self.vars;
        let told = explain::text_bar(toks, k, reason, |name| vars.contains_key(name));
        let line = toks.get(told.token).map(|t| self.lines.line(t.start));
        self.tell("L3.text_only", Some(at), line, Some(told.text));
        if let Some(issue) = self
            .errors
            .last_mut()
            .filter(|i| i.at.as_deref() == Some(at))
        {
            issue.what = told.what;
        }
    }

    fn error_line(&mut self, code: &str, line: u32) {
        self.push(false, code, None, Some(line));
    }

    fn warn(&mut self, code: &str, at: Option<&str>) {
        self.push(true, code, at, None);
    }

    /// An error with the refused token `what` (see [`crate::report::message`]).
    fn error_what(&mut self, code: &str, what: &str, at: &str) {
        self.push_what(false, code, Some(what), Some(at), None);
    }

    fn listed(&mut self, list: &[&str], name: &str, at: &str) {
        let word = format!("\\{name}");
        if !list.contains(&name) {
            self.error_what("music.unsupported", &word, at);
        }
    }

    /// Errors that only follow from another one say so and name its line: the reader who
    /// corrected them first would damage a correct place.
    fn follow_ups(&mut self) {
        self.bar_follow_ups();
        // An invisible character breaks the word or sign it touches.
        let mut unseen: HashSet<u32> = HashSet::new();
        let mut unseen_in: HashSet<&str> = HashSet::new();
        let mut depth = 0usize;
        let mut names = self.names.iter().peekable();
        let mut name = "";
        for (k, t) in self.toks.iter().enumerate() {
            if let Some((n, _)) = names.next_if(|(_, first)| *first <= k) {
                (name, depth) = (n, 0);
            }
            match t.kind {
                Kind::BraceOpen | Kind::SimOpen => depth += 1,
                Kind::BraceClose | Kind::SimClose => depth = depth.saturating_sub(1),
                _ => {}
            }
            if explain::unseen_in(t) {
                unseen.insert(self.lines.line(t.start));
                if depth > 0 {
                    unseen_in.insert(name);
                }
            }
        }
        if let Some(first) = unseen.iter().min().copied() {
            for issue in &mut self.errors {
                let at = issue.at.as_deref().unwrap_or("");
                let within = unseen_in.contains(at) && issue.line == self.defs.get(at).copied();
                let here = issue.line.is_some_and(|l| unseen.contains(&l));
                if issue.code == "file.version" {
                    continue;
                }
                if within || here {
                    issue.detail = Some(explain::UNSEEN.to_string());
                } else if follows_unread(&issue.code)
                    || matches!(issue.code.as_str(), "file.score" | "name.shape")
                {
                    issue.detail = Some(explain::follows(first));
                }
            }
            // In `\score` no error stands at its line.
            let named = |i: &Issue| i.detail.as_deref() == Some(explain::UNSEEN);
            if !self.errors.iter().any(named) {
                let score = |i: &&mut Issue| i.at.as_deref() == Some(r"\score");
                if let Some(issue) = self.errors.iter_mut().find(score) {
                    issue.line = Some(first);
                    issue.detail = Some(explain::UNSEEN.to_string());
                }
            }
            return;
        }
        // A `}` too many or a `{` too few.
        if let Some((name, line)) = &self.closed_early {
            for issue in &mut self.errors {
                let length =
                    issue.code == "L1.bar_length" && issue.at.as_deref() == Some(name.as_str());
                if follows_unread(&issue.code)
                    || length
                    || matches!(issue.code.as_str(), "file.score" | "pickup")
                    || issue.code == "L1.outside_bars" && issue.at.is_none()
                {
                    issue.detail = Some(explain::follows(*line));
                }
            }
            return;
        }
        if let Some(line) = self.no_score {
            for issue in &mut self.errors {
                if matches!(issue.code.as_str(), "asm.unreferenced" | "file.score") {
                    issue.detail = Some(explain::follows(line));
                }
            }
        }
        // `mel.2 = { \mel.1 }`: the model holds that bar as an assembly.
        let nested: HashMap<&str, String> = self
            .vars
            .iter()
            .filter(|(name, (kind, _))| *kind == VarKind::Assembly && name.contains('.'))
            .filter_map(|(name, (_, value))| Some((*name, first_bar_ref(value)?)))
            .collect();
        let lines = nested.keys().filter_map(|name| self.defs.get(*name));
        if let Some(line) = lines.min().copied() {
            for issue in &mut self.errors {
                let code = issue.code.as_str();
                let within = issue.at.as_deref().and_then(|at| nested.get_key_value(at));
                if let Some((name, reference)) = within {
                    if code.starts_with("asm.")
                        || matches!(code, "name.shape" | "L1.outside_bars" | "bar.placement")
                    {
                        issue.detail = explain::bar_in_bar(name, reference);
                    }
                } else if follows_unread(code) {
                    issue.detail = Some(explain::follows(line));
                }
            }
        }
        // After an open quote the rest of the text is read inside out.
        let quote = self
            .toks
            .iter()
            .find(|t| odd_quote(t))
            .filter(|_| self.errors.iter().any(|i| i.code == "string.newline"))
            .map(|t| self.lines.line(t.start));
        if let Some(quote) = quote {
            for issue in &mut self.errors {
                if follows_unread(&issue.code) || issue.code == "file.score" {
                    issue.detail = Some(explain::follows(quote));
                }
            }
            return;
        }
        // Music outside the bars that a broken command or name of the same place leaves.
        let place = |i: &Issue| {
            i.at.as_deref()
                .map(|a| a.trim_start_matches('\\').to_string())
        };
        let broken: HashMap<String, String> = self
            .errors
            .iter()
            .rev()
            .filter(|i| matches!(i.code.as_str(), "L1.duration" | "L1.syntax" | "L2.verbatim"))
            .filter_map(|i| Some((place(i)?, i.detail.clone()?)))
            .collect();
        for issue in &mut self.errors {
            if issue.code == "L1.outside_bars" && issue.detail.is_none() {
                issue.detail = place(issue).and_then(|p| broken.get(&p).cloned());
            }
        }
        // Definitions the tokens show and the model does not hold, after a mistake that hid
        // them.
        let bars: HashSet<String> = self
            .score
            .measures
            .iter()
            .flat_map(|m| m.bars.keys().map(move |s| format!("{s}.{}", m.label)))
            .collect();
        let unread: HashMap<&str, u32> = self
            .names
            .iter()
            .filter(|(n, _)| !bars.contains(n) && !self.vars.contains_key(n.as_str()))
            .map(|(n, k)| (n.as_str(), self.lines.line(self.toks[*k].start)))
            .chain(self.misnamed.iter().map(|(n, line)| (n.as_str(), *line)))
            .collect();
        let misnamed: HashSet<u32> = self.misnamed.iter().map(|(_, line)| *line).collect();
        let Some(first) = unread.values().min().copied() else {
            return;
        };
        // The last mistake before it, on a line of its own if there is one.
        let bar = |i: &&Issue| i.code == "L3.text_only";
        let causes = |of: &dyn Fn(&&Issue) -> bool| -> Vec<u32> {
            let lines = self.errors.iter().filter(of).filter_map(|i| i.line);
            lines.filter(|l| *l <= first).collect()
        };
        let top = |i: &&Issue| bar(i) || i.code == "file.forbidden" && i.at.is_none();
        let mut all = causes(&top);
        all.extend(misnamed.iter().filter(|l| **l <= first));
        let before = all.iter().filter(|l| **l < first).max();
        let Some(cause) = before.or(all.iter().max()).copied() else {
            return;
        };
        let in_bar = causes(&bar).contains(&cause);
        for issue in &mut self.errors {
            // What a bar with a wrong brace leaves at top level.
            let rest = issue.code == "file.forbidden"
                && issue.at.is_none()
                && issue.detail.is_none()
                && (in_bar || issue.line > Some(cause));
            if !follows_unread(&issue.code) && !rest {
                continue;
            }
            let name = issue.at.as_deref().unwrap_or("");
            issue.detail = match unread.get(name) {
                Some(line) if misnamed.contains(line) => explain::unread(name, *line, *line),
                Some(line) => explain::unread(name, *line, cause),
                None => Some(explain::follows(cause)),
            };
        }
    }

    /// Errors of a bar that follow from another one of the same bar, and references without
    /// their dot.
    fn bar_follow_ups(&mut self) {
        let no_length: HashSet<String> = self
            .errors
            .iter()
            .filter(|i| i.code == "L1.duration")
            .filter_map(|i| i.at.clone())
            .collect();
        let drum_key: HashSet<String> = self
            .errors
            .iter()
            .filter(|i| i.detail.as_deref() == Some(explain::DRUM_KEY))
            .filter_map(|i| i.at.clone())
            .collect();
        // `\mel1` for `\mel.1`.
        let mut dotless: HashMap<String, u32> = HashMap::new();
        for w in self.toks.windows(2) {
            if w[0].kind == Kind::Reference && w[1].kind == Kind::Number && !w[1].space {
                let written = format!("{}{}", w[0].name(), w[1].text);
                if let Some((stream, number)) = explain::stream_bar(&written, &self.score.streams) {
                    let line = self.lines.line(w[0].start);
                    dotless.entry(format!("{stream}.{number}")).or_insert(line);
                }
            }
        }
        for name in self.vars.keys() {
            if let Some((stream, number)) = explain::stream_bar(name, &self.score.streams) {
                let line = self.defs.get(*name).copied().unwrap_or(1);
                self.misnamed.push((format!("{stream}.{number}"), line));
            }
        }
        for issue in &mut self.errors {
            let at = issue.at.as_deref().unwrap_or("");
            match issue.code.as_str() {
                "music.beam" if no_length.contains(at) => {
                    issue.detail = Some(explain::BEAM_UNSURE.to_string());
                }
                "drummode" if drum_key.contains(at) => {
                    issue.detail = Some(explain::DRUM_KEY.to_string());
                }
                "drummode" if issue.detail.is_none() => {
                    issue.detail = issue.what.as_deref().and_then(explain::drum_mark);
                }
                "asm.unreferenced" => {
                    if let Some(line) = dotless.get(at) {
                        issue.detail = Some(explain::follows(*line));
                    }
                }
                _ => {}
            }
        }
    }

    fn finish(mut self) -> Verdict {
        let order = |v: &mut Vec<Issue>| {
            v.sort_by_key(|i| i.line.unwrap_or(u32::MAX));
            let mut seen = HashSet::new();
            v.retain(|i| seen.insert((i.code.clone(), i.at.clone(), i.what.clone(), i.line)));
        };
        order(&mut self.errors);
        order(&mut self.warnings);
        // Slurs that do not pair leave one of them open, and the rest of a broken command gives
        // its message once more.
        let unpaired: HashSet<Option<String>> = self
            .errors
            .iter()
            .filter(|i| i.what.as_deref() == Some("slur:order"))
            .map(|i| i.at.clone())
            .collect();
        let mut seen = HashSet::new();
        self.errors.retain(|i| {
            let rest = matches!(i.what.as_deref(), Some("slur:open" | "slur:close"));
            let text = crate::report::message(i);
            !(rest && unpaired.contains(&i.at))
                && seen.insert((i.code.clone(), i.at.clone(), i.line, text))
        });
        let engravable = self.errors.is_empty();
        Verdict {
            errors: self.errors,
            warnings: self.warnings,
            engravable,
        }
    }

    // ---- layer 1 ---------------------------------------------------------------------------------

    fn findings(&mut self) {
        if self.parsed.findings.is_empty() {
            return;
        }
        let toks = Rc::clone(&self.toks);
        for f in &self.parsed.findings {
            if f.rule == "L3.text_only" {
                continue;
            }
            // The tonic of a `\key` with an unknown mode is no note (`broken_keys`).
            if f.rule == "L1.duration" && self.broken_key_in(&f.location) {
                continue;
            }
            let at = f.location.clone();
            let k = f.offset.and_then(|o| explain::token_at(&toks, o));
            let detail =
                k.and_then(|k| explain::finding(&toks, k, f.rule, &f.detail, &self.score.streams));
            let line = k.map(|k| self.lines.line(toks[k].start));
            self.tell(f.rule, Some(&at), line, detail);
        }
        for meas in &self.score.measures {
            for (stream, bar) in &meas.bars {
                if let Bar::TextOnly(b) = bar {
                    // A drum bar with voices is read by the front from the export parse, as
                    // far as `drum_bar_readable` says: no group inside a voice.
                    let drums = b.lily.trim_start().starts_with("\\drummode");
                    if !drums || !ariolos_engrave::drum_bar_readable(&b.lily) {
                        let at = format!("{stream}.{}", meas.label);
                        self.text_only(&toks, &at, &b.reason);
                    }
                }
            }
        }
    }

    // ---- layer 2, tokens -------------------------------------------------------------------------

    /// File order, `\version`, comments, strings and bar grouping, from the tokens.
    fn tokens(&mut self) {
        let toks = Rc::clone(&self.toks);
        let lines = self.lines.clone();
        let line = |t: &Token| lines.line(t.start);
        // `\version "2.26.0"` first. The lexer passes over a byte order mark at the start,
        // which is text before `\version` all the same.
        let first = toks.first();
        let version_ok = !self.text.starts_with('\u{feff}')
            && first.is_some_and(|t| t.text == "\\version")
            && toks
                .get(1)
                .is_some_and(|t| t.kind == Kind::String && t.text == "\"2.26.0\"");
        if !version_ok {
            let at = toks
                .iter()
                .find(|t| t.text == "\\version")
                .or(first)
                .map_or(1, line);
            self.error_line("file.version", at);
            if self.text.starts_with('\u{feff}') {
                if let Some(issue) = self.errors.last_mut() {
                    issue.detail = Some(r"An invisible character (a byte order mark) stands before \version. Remove it: save the file as UTF-8 without a byte order mark.".to_string());
                }
            }
        }
        // The line of the first open quote, and of the first item that is none.
        let mut quote = toks
            .iter()
            .find(|t| odd_quote(t))
            .filter(|t| t.kind == Kind::Reference)
            .map(line);
        let mut stray: Option<u32> = None;
        // The definition read last and the line of its last sign; whether the text after it was
        // searched for a `}` too many; the line of the one that closes it too early.
        let mut last: Option<(u8, String, u32)> = None;
        let mut searched = false;
        let mut early: Option<u32> = None;
        // `max_rank` without such items.
        let mut real_rank = 0u8;
        let mut depth = 0usize;
        // The top-level item being read and whether its value is still open at depth 0.
        let mut current: Option<(u8, String)> = None;
        let mut in_value = false;
        let mut max_rank = 0u8;
        let mut bars: Vec<(String, String, u32)> = Vec::new();
        let mut score_seen = false;
        let mut i = 0;
        while i < toks.len() {
            let t = &toks[i];
            if t.kind == Kind::BlockComment {
                self.error_line("comment.place", line(t));
            }
            if t.kind == Kind::String && t.text.contains('\n') {
                self.error_line("string.newline", line(t));
                if let Some(issue) = self.errors.last_mut() {
                    issue.detail = Some(match quote {
                        Some(first) => explain::follows(first),
                        None => explain::ODD_QUOTE.to_string(),
                    });
                }
                quote = quote.or(Some(line(t)));
            }
            if is_command(t, "\\clef") {
                if let Some(name) = unquoted_clef(&toks[i + 1..]) {
                    let at = current.as_ref().map(|(_, n)| n.clone());
                    self.push_what(
                        false,
                        "clef.unknown",
                        Some(&name),
                        at.as_deref(),
                        Some(line(t)),
                    );
                    if let Some(issue) = self.errors.last_mut() {
                        issue.detail = Some(format!(
                            r#"The clef name {name} needs quotes. Write \clef "{name}"."#
                        ));
                    }
                }
            }
            let opens = matches!(t.kind, Kind::BraceOpen | Kind::SimOpen);
            let closes = matches!(t.kind, Kind::BraceClose | Kind::SimClose);
            if depth > 0 {
                if t.kind == Kind::LineComment {
                    if let Some((3, at)) = &current {
                        let at = at.clone();
                        self.push(false, "comment.place", Some(&at), Some(line(t)));
                    }
                }
                if opens {
                    depth += 1;
                } else if closes {
                    depth -= 1;
                    if depth == 0 {
                        in_value = false;
                        if let Some((rank @ 3..=5, name)) =
                            current.as_ref().filter(|(_, n)| !n.is_empty())
                        {
                            // A `>>` that ends it stands for something else, a `>` for example.
                            last = (t.kind == Kind::BraceClose)
                                .then(|| (*rank, name.clone(), line(t)));
                            searched = false;
                            early = None;
                        }
                    }
                }
                i += 1;
                continue;
            }
            if t.kind.is_comment() {
                i += 1;
                continue;
            }
            if in_value {
                if opens {
                    depth += 1;
                } else if matches!(
                    t.kind,
                    Kind::String | Kind::Number | Kind::Fraction | Kind::Scheme | Kind::Reference
                ) {
                    in_value = false;
                }
                i += 1;
                continue;
            }
            // A new top-level item.
            let (rank, name, skip): (u8, String, usize) = if t.text == "\\version" {
                (0, "\\version".into(), 1)
            } else if t.text == "\\language" {
                (1, "\\language".into(), 1)
            } else if is_command(t, "\\header") {
                (2, "\\header".into(), 1)
            } else if is_command(t, "\\score") {
                score_seen = true;
                (6, "\\score".into(), 1)
            } else if ["\\paper", "\\layout", "\\midi"]
                .iter()
                .any(|w| is_command(t, w))
            {
                self.push(false, "file.blocks", None, Some(line(t)));
                (2, t.text.clone(), 1)
            } else if let Some((name, label, used)) = definition(&toks[i..]) {
                let l = line(t);
                match label {
                    Some(label) => {
                        let at = format!("{name}.{label}");
                        self.defs.entry(at.clone()).or_insert(l);
                        bars.push((name, label, l));
                        (3, at, used)
                    }
                    None => {
                        self.defs.entry(name.clone()).or_insert(l);
                        // Helpers are forbidden wherever they stand (`file.forbidden`).
                        let rank = match self.vars.get(name.as_str()) {
                            Some((VarKind::Lyrics, _)) => 4,
                            Some((VarKind::Assembly, _)) => 5,
                            _ => max_rank.max(3),
                        };
                        (rank, name, used)
                    }
                }
            } else {
                // Top-level music, markup or a command outside variables and `\score`.
                self.push(false, "file.forbidden", None, Some(line(t)));
                if let Some(issue) = self.errors.last_mut() {
                    if let (false, true, Some((_, name, at))) = (searched, closes, &last) {
                        // Behind a value of several lines, not `d''4 } }`.
                        if *at < line(t) {
                            let start = self.defs.get(name).copied().unwrap_or(*at);
                            issue.detail = explain::one_too_many(name, start);
                            early = Some(line(t));
                            self.closed_early
                                .get_or_insert_with(|| (name.clone(), line(t)));
                        }
                    }
                    if let (false, false, Some((rank, name, at))) = (searched, closes, &last) {
                        if closes_too_often(&toks[i..]) {
                            early = Some(*at);
                            issue.detail = explain::early_close(name, *at, *rank == 5);
                            self.closed_early.get_or_insert_with(|| (name.clone(), *at));
                        }
                    }
                    if let (Some(at), None) = (early, &issue.detail) {
                        issue.detail = Some(explain::follows(at));
                    } else if early.is_none() {
                        if let Some((text, defines)) =
                            explain::top_level(&toks, i, &self.score.streams)
                        {
                            issue.detail = Some(text);
                            self.misnamed.extend(defines.map(|n| (n, line(t))));
                        }
                    }
                    if t.text.eq_ignore_ascii_case(r"\score") || t.text == "score" {
                        self.no_score = self.no_score.or(Some(line(t)));
                    }
                    searched = true;
                }
                stray = stray.or(Some(line(t)));
                (5, String::new(), 0)
            };
            if matches!(rank, 0 | 1 | 2 | 6) {
                self.defs.entry(name.clone()).or_insert(line(t));
            }
            if score_seen && rank < 6 {
                self.push(false, "file.score", None, Some(line(t)));
            }
            if rank < max_rank && !name.is_empty() {
                let at = name.clone();
                self.push(false, "file.order", Some(&at), Some(line(t)));
                if let (Some(stray), Some(issue)) =
                    (stray.filter(|_| rank >= real_rank), self.errors.last_mut())
                {
                    issue.detail = Some(explain::follows(stray));
                }
            }
            max_rank = max_rank.max(rank);
            if !name.is_empty() {
                real_rank = real_rank.max(rank);
            }
            current = Some((rank, name));
            in_value = true;
            i += skip.max(1);
            if skip == 0 {
                // An expression: its first token is part of the value.
                if opens {
                    depth += 1;
                } else {
                    in_value = false;
                }
            }
        }
        self.grouping(&bars);
    }

    /// `bar.grouping`: a measure's bar variables stand together, streams in one order.
    fn grouping(&mut self, bars: &[(String, String, u32)]) {
        let order: HashMap<&str, usize> = self
            .score
            .streams
            .iter()
            .enumerate()
            .map(|(k, s)| (s.as_str(), k))
            .collect();
        let mut done: HashSet<&str> = HashSet::new();
        let mut current: Option<&str> = None;
        let mut last_stream: Option<usize> = None;
        let mut bad = Vec::new();
        for (stream, label, line) in bars {
            if current != Some(label.as_str()) {
                if let Some(c) = current {
                    done.insert(c);
                }
                if done.contains(label.as_str()) {
                    bad.push((format!("{stream}.{label}"), *line));
                }
                current = Some(label);
                last_stream = None;
            }
            let k = order.get(stream.as_str()).copied();
            if let (Some(k), Some(prev)) = (k, last_stream) {
                if k <= prev {
                    bad.push((format!("{stream}.{label}"), *line));
                }
            }
            if k.is_some() {
                last_stream = k;
            }
        }
        for (at, line) in bad {
            self.push(false, "bar.grouping", Some(&at), Some(line));
        }
    }

    // ---- layer 2, model ----------------------------------------------------------------------------

    fn model(&mut self) {
        self.top_level();
        let shown = self.score_tree();
        self.lyric_places();
        self.assemblies(&shown);
        self.bars(&shown);
        self.split_lyrics();
    }

    /// Where each `\new Lyrics` stands, as the front reads it (`front.rs group_level`,
    /// `lyrics_context`): `\lyricsto "voice" \verse` with a lyric variable, in the `<< >>` of
    /// the staff that holds `\new Voice = "voice"`, after that staff (other lyric lines of
    /// the staff between them). Else `lyrics.form` with `lyrics:voice` (no voice of that
    /// name before it) or `lyrics:place`.
    fn lyric_places(&mut self) {
        let score = self.score;
        let mut walk = LyricWalk::default();
        for t in score.head.iter().chain(&score.tail) {
            let Top::Score(s) = t else { continue };
            for e in &s.items {
                if let ScoreEntry::Item(it) = e {
                    self.lyric_group(it, &mut walk);
                }
            }
        }
    }

    fn lyric_group(&mut self, it: &Item, walk: &mut LyricWalk) {
        match it {
            Item::Sim(g) => {
                let mut before: Option<usize> = None;
                for x in &g.items {
                    match x {
                        Item::Comment(_) => {}
                        Item::Context(c) if c.context == "Lyrics" => {
                            self.lyric_line(c, before, walk);
                        }
                        Item::Context(c) if c.context == "Staff" => {
                            self.lyric_group(x, walk);
                            before = walk.staves.checked_sub(1);
                        }
                        _ => {
                            self.lyric_group(x, walk);
                            before = None;
                        }
                    }
                }
            }
            Item::Seq(g) => {
                if let [x] = non_comment(&g.items).as_slice() {
                    self.lyric_group(x, walk);
                }
            }
            Item::Context(c) if c.context == "Lyrics" => self.lyric_line(c, None, walk),
            Item::Context(c) if matches!(c.context.as_str(), "Staff" | "DrumStaff") => {
                let staff = walk.staves;
                walk.staves += 1;
                let mut inner_lyrics = false;
                crate::transforms::tree::walk(&c.music, &mut |x| {
                    if let Item::Context(v) = x {
                        match v.context.as_str() {
                            "Voice" => {
                                if let Some(name) = &v.name {
                                    walk.voices.push((name.clone(), staff));
                                }
                            }
                            "Lyrics" => inner_lyrics = true,
                            _ => {}
                        }
                    }
                });
                if inner_lyrics {
                    self.error_what("lyrics.form", "lyrics:place", "\\score");
                }
            }
            Item::Context(c) => self.lyric_group(&c.music, walk),
            _ => {}
        }
    }

    /// One `\new Lyrics` line written after staff `before` (`None`: not after a staff).
    fn lyric_line(&mut self, c: &m::Context, before: Option<usize>, walk: &LyricWalk) {
        let Item::Lyricsto(l) = unwrap_one(&c.music) else {
            self.error_what("lyrics.form", "lyrics:place", "\\score");
            return;
        };
        let verse = match unwrap_one(&l.music) {
            Item::Ref(r) => r.name.as_str(),
            // Inline syllables: `L1.syntax` from the score tree.
            Item::Lyrics(_) => return,
            _ => {
                self.error_what("lyrics.form", "lyrics:place", "\\score");
                return;
            }
        };
        if !matches!(self.vars.get(verse), Some((VarKind::Lyrics, _))) {
            if self.vars.contains_key(verse) {
                self.error_what("lyrics.form", "lyrics:place", verse);
            } else {
                self.no_verse = Some(verse.to_string());
            }
            return;
        }
        match walk.voices.iter().find(|(name, _)| *name == l.voice) {
            None => self.error_what("lyrics.form", "lyrics:voice", verse),
            Some((_, staff)) if before != Some(*staff) => {
                self.error_what("lyrics.form", "lyrics:place", verse);
            }
            Some(_) => {}
        }
    }

    /// The assemblies whose voice a `\lyricsto` names, each once, in `\score` order.
    fn sung_assemblies(&self) -> Vec<String> {
        let score = self.score;
        let mut voices: HashMap<String, String> = HashMap::new();
        let mut sung: Vec<String> = Vec::new();
        for t in score.head.iter().chain(&score.tail) {
            let Top::Score(s) = t else { continue };
            for e in &s.items {
                let ScoreEntry::Item(it) = e else { continue };
                crate::transforms::tree::walk(it, &mut |x| match x {
                    Item::Context(c) if c.context == "Voice" => {
                        if let (Some(n), Some(asm)) = (&c.name, first_ref(&c.music)) {
                            voices.entry(n.clone()).or_insert(asm);
                        }
                    }
                    Item::Lyricsto(l) => sung.push(l.voice.clone()),
                    _ => {}
                });
            }
        }
        let mut done = HashSet::new();
        sung.iter()
            .filter_map(|v| voices.get(v).filter(|a| done.insert(*a)).cloned())
            .collect()
    }

    /// `lyrics.split`: a `\lyricsto` voice of which a bar splits into `<< \\ >>` voices.
    /// Lyrics follow one voice, and which one LilyPond's `\lyricsto` follows
    /// there the engraver front does not say: it refuses the text. At the first such bar.
    fn split_lyrics(&mut self) {
        let score = self.score;
        let split = |items: &[Item]| {
            let mut found = false;
            for x in items {
                crate::transforms::tree::walk(x, &mut |y| {
                    if let Item::Sim(g) = y {
                        found |= g.items.iter().any(|z| matches!(z, Item::VoiceSep(_)));
                    }
                });
            }
            found
        };
        for asm in self.sung_assemblies() {
            let Some(value) = score.head.iter().chain(&score.tail).find_map(|t| match t {
                Top::Assign(a) if a.name == asm => Some(&a.value),
                _ => None,
            }) else {
                continue;
            };
            let mut refs: Vec<(String, String)> = Vec::new();
            crate::transforms::tree::walk(value, &mut |x| {
                if let Item::BarRef(r) = x {
                    refs.push((r.stream.clone(), r.label.clone()));
                }
            });
            let first = refs.into_iter().find(|(stream, label)| {
                score.measures.iter().any(|m| {
                    m.label == *label
                        && matches!(m.bars.get(stream), Some(Bar::Structured(b)) if split(&b.items))
                })
            });
            if let Some((stream, label)) = first {
                self.error("lyrics.split", Some(&format!("{stream}.{label}")));
            }
        }
    }

    /// Header, blocks, `\score` and the top-level variables.
    fn top_level(&mut self) {
        let score = self.score;
        let mut headers = 0;
        let mut scores = 0;
        let tops: Vec<&Top> = score.head.iter().chain(&score.tail).collect();
        let last_code = tops.iter().rposition(|t| !matches!(t, Top::Comment(_)));
        for (k, top) in tops.iter().enumerate() {
            match top {
                Top::Block(b) => match b.head {
                    TopHead::Header => {
                        headers += 1;
                        self.header(&b.items);
                    }
                    // Placed by the token scan, with its line.
                    TopHead::Paper | TopHead::Layout | TopHead::Midi => {}
                },
                Top::Score(s) => {
                    scores += 1;
                    if Some(k) != last_code {
                        self.error("file.score", Some("\\score"));
                    }
                    self.score_block(&s.items);
                }
                Top::Assign(a) => self.variable(&a.name, &a.value),
                Top::Expr(e) => {
                    if timed(&e.value) {
                        self.error("L1.outside_bars", None);
                    }
                }
                Top::Comment(_) => {}
            }
        }
        if headers != 1 {
            self.error("file.header", None);
        }
        if scores != 1 {
            self.error("file.score", Some("\\score"));
        }
        for meas in &score.measures {
            if label_value(&meas.label).is_none() {
                let stream = meas.bars.keys().next().cloned().unwrap_or_default();
                let at = format!("{stream}.{}", meas.label);
                self.error("name.shape", Some(&at));
            }
        }
        for stream in &score.streams {
            if KEYWORDS.contains(&stream.as_str()) || note_word(stream) {
                self.error("name.keyword", Some(stream));
            }
        }
        self.labels();
    }

    /// `bar.labels`: decimal labels rising by one from 0 (pickup) or 1.
    fn labels(&mut self) {
        let score = self.score;
        let mut prev: Option<u64> = None;
        for (k, meas) in score.measures.iter().enumerate() {
            let Some(v) = label_value(&meas.label) else {
                continue;
            };
            let ok = match prev {
                None => v == 1 || (v == 0 && k == 0),
                Some(p) => v == p + 1,
            };
            if !ok {
                let stream = meas.bars.keys().next().cloned().unwrap_or_default();
                let at = format!("{stream}.{}", meas.label);
                self.error("bar.labels", Some(&at));
            }
            prev = Some(v);
        }
    }

    fn header(&mut self, items: &[BlockItem]) {
        let line = self.defs.get("\\header").copied();
        let issue = |c: &mut Checker<'a>, at: Option<&str>| c.push(false, "file.header", at, line);
        let mut tagline = false;
        for it in items {
            match it {
                BlockItem::Comment(_) => {}
                BlockItem::Assign(a) if a.name == "tagline" => {
                    tagline = a.value.trim() == "##f";
                    if !tagline {
                        issue(self, Some("tagline"));
                    }
                }
                BlockItem::Assign(a)
                    if HEADER_FIELDS.contains(&a.name.as_str()) && plain_string(&a.value) => {}
                // A field strict notation does not list, as the import names it.
                BlockItem::Assign(a) if !HEADER_FIELDS.contains(&a.name.as_str()) => {
                    self.push(false, "header.field", Some(&a.name), line);
                }
                BlockItem::Assign(a) => issue(self, Some(&a.name)),
                _ => issue(self, None),
            }
        }
        if !tagline {
            issue(self, Some("tagline"));
        }
    }

    /// `\score`: one music expression, then `\layout {}` and `\midi {}`.
    fn score_block(&mut self, entries: &[ScoreEntry]) {
        let mut music = 0;
        let (mut layout, mut midi) = (0, 0);
        for e in entries {
            match e {
                ScoreEntry::Item(Item::Comment(_)) => {}
                ScoreEntry::Item(it) => {
                    music += 1;
                    if layout + midi > 0 {
                        self.error("file.score", Some("\\score"));
                    }
                    if timed(it) {
                        self.error("L1.outside_bars", Some("\\score"));
                    }
                }
                ScoreEntry::Block(b) => {
                    let empty = b.items.iter().all(|i| matches!(i, BlockItem::Comment(_)));
                    match b.head {
                        ScoreHead::Layout => layout += 1,
                        ScoreHead::Midi => midi += 1,
                        ScoreHead::Header => {
                            self.error("file.header", Some("\\score"));
                            continue;
                        }
                    }
                    if !empty {
                        self.error("file.blocks", Some("\\score"));
                    }
                }
            }
        }
        if music != 1 {
            self.error("file.score", Some("\\score"));
        }
        if layout != 1 || midi != 1 {
            self.error("file.blocks", Some("\\score"));
        }
    }

    fn variable(&mut self, name: &str, value: &Item) {
        if KEYWORDS.contains(&name) || note_word(name) {
            self.error("name.keyword", Some(name));
        }
        match var_kind(value) {
            VarKind::Lyrics => {
                if !ascii_letters(name) {
                    self.error("name.shape", Some(name));
                }
                if let Item::Lyrics(l) = value {
                    self.syllables(&l.items, name);
                }
            }
            VarKind::Assembly => {
                if !ascii_letters(name) {
                    self.error("name.shape", Some(name));
                }
                let keys = match value {
                    Item::Seq(g) => broken_keys(&g.items),
                    _ => Vec::new(),
                };
                let tonic = |x: &Item| keys.iter().any(|k| std::ptr::eq(x, *k));
                let music = match value {
                    Item::Seq(g) if !keys.is_empty() => {
                        g.items.iter().any(|x| !tonic(x) && timed(x))
                    }
                    _ => timed(value),
                };
                if music {
                    let (line, detail) = self.key_without_mode(name).unzip();
                    self.tell("L1.outside_bars", Some(name), line, detail);
                }
            }
            VarKind::Other => {
                // Helpers (`global`, `globalMusic`, pickup helpers), top-level music, markup,
                // `\lyrics` and `\addlyrics` variables.
                let sign = |c: char| matches!(c, '_' | '-') || c.is_ascii_digit();
                let detail = Some(name.split('.').next().unwrap_or(name))
                    .filter(|n| n.contains(sign))
                    .and_then(|n| {
                        let streams = &self.score.streams;
                        explain::bad_name(n, if n == name { streams } else { &[] })
                    });
                self.tell("file.forbidden", Some(name), None, detail.clone());
                if timed(value) {
                    self.tell("L1.outside_bars", Some(name), None, detail);
                }
            }
        }
    }

    /// Line and message for a `\key` of the assembly `name` that has a tonic and no mode.
    fn key_without_mode(&self, name: &str) -> Option<(u32, String)> {
        let tonic = explain::key_without_mode(&self.toks[self.span(name)])?;
        Some((self.lines.line(tonic.start), explain::no_mode(&tonic.text)?))
    }

    /// A verse's syllables: syllables, `--`, `__`, `_`, elisions and stanza labels.
    /// A label belongs to the next nonempty syllable; skips and comments do not consume it.
    /// `\set` / `\unset ignoreMelismata` accept boolean values only. A duration, an empty elision part,
    /// a label without a following syllable and any other command are `lyrics.form`.
    fn syllables(&mut self, items: &[m::Syllable], name: &str) {
        let mut stanza = false;
        for it in items {
            match it {
                m::Syllable::Text(t) => {
                    if t.dur.is_some() {
                        self.error_what("lyrics.form", "lyrics:duration", name);
                    }
                    let quoted = t.text.starts_with('"');
                    let text = if quoted {
                        match unquote_plain(&t.text) {
                            Some(s) => s,
                            None => {
                                self.error("lyrics.form", Some(name));
                                continue;
                            }
                        }
                    } else {
                        t.text.replace('_', " ")
                    };
                    if text.contains('~') && text.split('~').any(|part| part.trim().is_empty()) {
                        self.error_what("lyrics.form", "lyrics:tilde", name);
                    }
                    if !text.trim().is_empty() {
                        stanza = false;
                    }
                }
                m::Syllable::Lily(l) => match lyric_command(&l.lily) {
                    Ok(r"\set:stanza") => stanza = true,
                    Ok(_) => {}
                    Err(what) => self.error_what("lyrics.form", &what, name),
                },
                m::Syllable::Skip(_) | m::Syllable::Comment(_) => {}
            }
        }
        if stanza {
            self.error_what("lyrics.form", "lyrics:stanza", name);
        }
    }

    /// The `\score` tree: parts, `\with`, names, instruments; what each assembly is shown as.
    fn score_tree(&mut self) -> HashMap<String, Shown> {
        let mut shown: HashMap<String, Shown> = HashMap::new();
        let mut parts: Vec<(Option<String>, bool, bool)> = Vec::new();
        let score = self.score;
        let music: Vec<&Item> = score
            .head
            .iter()
            .chain(&score.tail)
            .filter_map(|t| match t {
                Top::Score(s) => Some(s),
                _ => None,
            })
            .flat_map(|s| &s.items)
            .filter_map(|e| match e {
                ScoreEntry::Item(it) => Some(it),
                ScoreEntry::Block(_) => None,
            })
            .collect();
        for it in music {
            self.tree(it, Parent::Top, &mut shown, &mut parts);
        }
        if parts.len() >= 2 {
            for (at, named, short) in &parts {
                if !(*named && *short) {
                    self.warn("label.missing", at.as_deref());
                }
            }
        }
        shown
    }

    fn tree(
        &mut self,
        it: &Item,
        parent: Parent,
        shown: &mut HashMap<String, Shown>,
        parts: &mut Vec<(Option<String>, bool, bool)>,
    ) {
        match it {
            Item::Sim(g) | Item::Seq(g) => {
                for x in &g.items {
                    self.tree(x, parent, shown, parts);
                }
            }
            Item::Ref(r) if !self.vars.contains_key(r.name.as_str()) => {
                // `\score { \new Staff \melody }` without `melody = …` (a fragment of a file
                // that is put together from several).
                let line = self.reference_line(&r.name);
                let assemblies = self
                    .vars
                    .iter()
                    .filter(|(_, (kind, _))| *kind == VarKind::Assembly)
                    .map(|(name, _)| *name);
                let close = explain::close_names(&r.name, assemblies);
                let detail = match self.with_digits(&r.name) {
                    Some(name) => explain::bad_name(&name, &self.score.streams),
                    None => explain::undefined(&r.name, &close),
                };
                self.tell("asm.undefined", Some(&r.name), line, detail);
            }
            Item::Ref(r) => {
                if matches!(parent, Parent::Top | Parent::Group | Parent::Keyboard) {
                    // `\score { \mel }`: a stream needs a staff.
                    self.error("file.score", Some(&r.name));
                }
                // One stream, one staff (the front refuses a stream shown twice).
                let assembly =
                    matches!(self.vars.get(r.name.as_str()), Some((VarKind::Assembly, _)));
                if assembly && !self.shown_once.insert(r.name.clone()) {
                    self.error("asm.streams", Some(&r.name));
                }
                let s = shown.entry(r.name.clone()).or_default();
                match parent {
                    Parent::Staff {
                        drum,
                        timpani,
                        staff,
                    }
                    | Parent::Voice {
                        drum,
                        timpani,
                        staff,
                        ..
                    } => {
                        s.drum |= drum;
                        s.timpani |= timpani;
                        s.staff = Some(staff);
                    }
                    _ => {}
                }
                if let Parent::Voice { pedal: true, .. } = parent {
                    s.pedal = true;
                }
                if s.midi.is_none() {
                    s.midi.clone_from(&self.part_midi);
                }
            }
            Item::Context(c) => self.context(c, parent, shown, parts),
            Item::Lyricsto(l) => self.tree(&l.music, parent, shown, parts),
            Item::Addlyrics(_) => self.error_what("L1.syntax", r"\addlyrics", "\\addlyrics"),
            Item::Lyrics(_) => self.error_what("L1.syntax", "lyrics:inline", "\\score"),
            Item::Comment(_) => {}
            // `\clef`, `\key`, `\time`, `\tempo`, `\bar` in `\score`: they go in the
            // assemblies. Notes there are `L1.outside_bars`.
            _ => {
                if !timed(it) {
                    let name = match it {
                        Item::Command(c) => format!("\\{}", c.name),
                        _ => command_word(it).to_string(),
                    };
                    let score = self.toks.iter().position(|t| t.text == "\\score");
                    let rest = score.map_or(&[][..], |k| &self.toks[k..]);
                    let found = rest.iter().position(|t| t.text == name);
                    let line = found.map(|k| self.lines.line(rest[k].start));
                    // The assembly of the same staff.
                    let assembly = found
                        .and_then(|k| rest[k..].iter().find(|t| t.kind == Kind::Reference))
                        .map(Token::name)
                        .filter(|n| self.vars.contains_key(n));
                    let what = Some(name.as_str()).filter(|n| !n.is_empty());
                    let detail = what.and_then(|w| explain::in_score(w, assembly));
                    self.tell_what("bar.placement", what, Some("\\score"), line, detail);
                }
            }
        }
    }

    /// The music of a staff or voice in `\score`, as the front reads it (`front.rs
    /// staff_music`): one stream, or several in `<< >>` each in its own `\new Voice`. Two
    /// streams without voices (`<< \a \b >>`) or one after the other (`{ \a \b }`) are
    /// `asm.streams` and `score_music`.
    fn staff_streams(&mut self, it: &Item) {
        let at = first_ref(it);
        let at = at.as_deref().unwrap_or("\\score");
        match it {
            Item::Sim(g) => {
                let xs = non_comment(&g.items);
                let bare = xs
                    .iter()
                    .filter(|x| matches!(x, Item::Ref(_) | Item::Sim(_) | Item::Seq(_)))
                    .count();
                if xs.len() > 1 && bare > 0 {
                    self.error("asm.streams", Some(at));
                }
            }
            Item::Seq(g) => {
                let xs = non_comment(&g.items);
                if xs.iter().filter(|x| matches!(x, Item::Ref(_))).count() > 1 {
                    self.error("score_music", Some(at));
                }
            }
            _ => {}
        }
    }

    /// The streams inside a context the front does not draw count as shown (they get the
    /// one error of their context, not `asm.unreferenced` besides).
    fn shown_inside(&mut self, it: &Item, shown: &mut HashMap<String, Shown>) {
        crate::transforms::tree::walk(it, &mut |x| {
            if let Item::Ref(r) = x {
                shown.entry(r.name.clone()).or_default();
            }
        });
    }

    /// The line of the first `\name` in the text (the reference to an undefined variable).
    fn reference_line(&self, name: &str) -> Option<u32> {
        self.refs.get(name).copied()
    }

    fn context(
        &mut self,
        c: &m::Context,
        parent: Parent,
        shown: &mut HashMap<String, Shown>,
        parts: &mut Vec<(Option<String>, bool, bool)>,
    ) {
        if c.keyword == ContextKeyword::Context {
            self.error_what("L1.syntax", r"\context", "\\context");
        }
        let with = With::read(c.with.as_deref());
        let first = first_ref(&c.music);
        let at = first.as_deref();
        let place = at.unwrap_or("\\score").to_string();
        let name = c.context.as_str();
        let in_staff = matches!(parent, Parent::Staff { .. } | Parent::Voice { .. });
        // A context the front does not draw is one error, raised before any other check of
        // it; the music inside is not checked.
        let refused = if crate::transforms::parts::OTHER_STAVES.contains(&name) {
            Some(("staff.kind", None))
        } else if !DRAWN_CONTEXTS.contains(&name) && name != "DrumVoice" {
            Some(("staff.context", Some(name)))
        } else if in_staff && !matches!(name, "Voice" | "DrumVoice" | "Lyrics")
            || matches!(parent, Parent::Voice { .. }) && name == "Voice"
        {
            // A staff holds streams and `\new Voice`s, a voice holds one stream: the name is
            // right, its place is not.
            Some(("staff.context", Some("context:nested")))
        } else {
            None
        };
        if let Some((code, what)) = refused {
            match what {
                Some(w) => self.error_what(code, w, &place),
                None => self.error(code, Some(&place)),
            }
            self.shown_inside(&c.music, shown);
            return;
        }
        if with.bad {
            self.error("part.with", at);
        }
        match name {
            "Staff" | "DrumStaff" => {
                let drum = name == "DrumStaff";
                let inner = matches!(parent, Parent::Keyboard);
                let timpani = with.midi.as_deref() == Some("timpani");
                if inner {
                    if with.name || with.short || with.midi.is_some() {
                        let line = at.and_then(|a| self.reference_line(a));
                        self.tell("part.with", at, line, Some(r"This staff stands inside a PianoStaff or GrandStaff, so its \with takes no name and no midiInstrument. Move them to the \with of the group.".to_string()));
                    }
                } else {
                    parts.push((first.clone(), with.name, with.short));
                    self.instrument(drum, with.midi.as_deref(), at);
                }
                let saved = if inner {
                    self.part_midi.clone()
                } else {
                    std::mem::replace(&mut self.part_midi, with.midi.clone())
                };
                let staff = self.staves;
                self.staves += 1;
                self.staff_names.push((c.name.clone(), drum));
                let parent = Parent::Staff {
                    drum,
                    timpani,
                    staff,
                };
                self.staff_streams(&c.music);
                self.tree(&c.music, parent, shown, parts);
                self.part_midi = saved;
            }
            "PianoStaff" | "GrandStaff" => {
                parts.push((first.clone(), with.name, with.short));
                if with.midi.is_none() {
                    let line = at.and_then(|a| self.reference_line(a));
                    self.tell("inst.gm", at, line, Some(format!(r#"This {name} has no midiInstrument. Write it once, on the group and not on its staves: \new {name} \with {{ midiInstrument = "acoustic grand" }} << … >>."#)));
                } else {
                    self.instrument(false, with.midi.as_deref(), at);
                }
                let saved = std::mem::replace(&mut self.part_midi, with.midi.clone());
                let staves = self.staves;
                self.tree(&c.music, Parent::Keyboard, shown, parts);
                self.part_midi = saved;
                self.keyboards.push(staves..self.staves);
                if self.staves == staves {
                    // A group without a staff (the front skips it).
                    self.error_what("file.score", "group:empty", &place);
                }
            }
            "StaffGroup" | "ChoirStaff" => {
                if with.midi.is_some() {
                    self.error("part.with", at);
                }
                if with.name || with.short {
                    self.warn("label.group", at);
                }
                let staves = self.staves;
                self.tree(&c.music, Parent::Group, shown, parts);
                if self.staves == staves {
                    self.error_what("file.score", "group:empty", &place);
                }
            }
            "Voice" | "DrumVoice" => {
                if c.with.as_ref().is_some_and(|w| !w.is_empty()) {
                    self.error("part.with", at);
                }
                let (drum, timpani, staff) = match parent {
                    Parent::Staff {
                        drum,
                        timpani,
                        staff,
                    } => (drum, timpani, Some(staff)),
                    _ => (false, false, None),
                };
                // A drum staff shows one drum stream, its voices written inside the bars
                // (`<< { hh8 … } \\ { bd4 … } >>`), not as contexts.
                if name == "DrumVoice" || drum {
                    self.error_what("drums.voice", name, &place);
                }
                let Some(staff) = staff else {
                    // `\new Voice` outside a staff.
                    self.error("file.score", Some(&place));
                    self.shown_inside(&c.music, shown);
                    return;
                };
                let pedal = c.name.as_deref() == Some("pedalControl");
                let parent = Parent::Voice {
                    drum,
                    timpani,
                    pedal,
                    staff,
                };
                self.staff_streams(&c.music);
                self.tree(&c.music, parent, shown, parts);
            }
            // Lyrics: `Checker::lyric_places`.
            _ => {
                if c.with.as_ref().is_some_and(|w| !w.is_empty()) {
                    self.error("part.with", at);
                }
            }
        }
    }

    /// `inst.gm`: a pitched part names an exact General MIDI instrument; a drum part none.
    fn instrument(&mut self, drum: bool, midi: Option<&str>, at: Option<&str>) {
        match (drum, midi) {
            (true, Some(_)) => self.error("part.with", at),
            (true, None) => {}
            // Exact: our players read names in any case, LilyPond's instrument equalizer does not.
            (false, Some(name)) if ariolos_musicxml::gm_name(name).as_deref() == Some(name) => {}
            (false, _) => {
                self.tell("inst.gm", at, None, midi.and_then(explain::instrument));
            }
        }
    }

    // ---- assemblies ----------------------------------------------------------------------------------

    fn assemblies(&mut self, shown: &HashMap<String, Shown>) {
        let score = self.score;
        let mut flat: Vec<(&str, &'a [Item], Vec<Asm<'a>>)> = Vec::new();
        // Assemblies with errors are left out of the comparison of repeats and changes (they
        // would differ as a consequence).
        let mut dirty: HashSet<&str> = HashSet::new();
        for (name, (kind, value)) in self.vars.clone() {
            if kind != VarKind::Assembly {
                continue;
            }
            // `cymbals = \drummode { \cymbals.1 | … }`: an assembly is a plain `{ }`.
            let g = match value {
                Item::Seq(g) => g,
                Item::Mode(md) => {
                    self.error("asm.shape", Some(name));
                    dirty.insert(name);
                    match &*md.music {
                        Item::Seq(g) => g,
                        _ => continue,
                    }
                }
                _ => continue,
            };
            let mut out = Vec::new();
            flatten(&g.items, &mut out);
            // `\key c \freygish`: one refusal for the three items the parser leaves.
            let keys = broken_keys(&g.items);
            if !keys.is_empty() {
                self.error_what("music.unsupported", "key:mode", name);
                let parts: Vec<&Item> = g
                    .items
                    .windows(3)
                    .filter(|w| keys.iter().any(|t| std::ptr::eq(*t, &w[1])))
                    .flat_map(|w| w.iter())
                    .collect();
                out.retain(
                    |a| !matches!(a, Asm::Other(x) if parts.iter().any(|p| std::ptr::eq(*p, *x))),
                );
            }
            flat.push((name, &g.items, out));
        }
        // Streams in score order of their assemblies; the first one holds tempo and marks.
        let mut by_stream: BTreeMap<&str, &str> = BTreeMap::new();
        let mut sequences: Vec<(&str, &str, Vec<&str>)> = Vec::new();
        for (name, _, items) in &flat {
            let mut streams: BTreeSet<&str> = BTreeSet::new();
            for it in items {
                if let Asm::Ref(s, _) = it {
                    streams.insert(s);
                }
            }
            if streams.len() != 1 {
                let stray = items.iter().find_map(|it| match it {
                    Asm::Ref(s, l) if !score.streams.iter().any(|x| x == s) => Some((*s, *l)),
                    _ => None,
                });
                let counted: Vec<(&str, usize, &str)> = streams
                    .iter()
                    .map(|s| {
                        let mut of = items.iter().filter_map(|it| match it {
                            Asm::Ref(x, l) if x == s => Some(*l),
                            _ => None,
                        });
                        let first = of.next().unwrap_or("");
                        (*s, 1 + of.count(), first)
                    })
                    .collect();
                let detail = match stray {
                    Some((s, l)) => explain::no_stream(s, l, &score.streams),
                    None => explain::mixed(name, &counted, |s, l| {
                        let of = score.measures.iter().filter(|m| m.label == l);
                        of.clone().any(|m| m.bars.contains_key(s))
                    }),
                };
                self.tell("asm.shape", Some(name), None, detail);
                continue;
            }
            let stream = *streams.iter().next().expect("one stream");
            if by_stream.insert(stream, name).is_some() {
                self.error("asm.shape", Some(name));
            }
            let labels = items
                .iter()
                .filter_map(|i| match i {
                    Asm::Ref(_, l) => Some(*l),
                    _ => None,
                })
                .collect();
            sequences.push((name, stream, labels));
            if !shown.contains_key(*name) {
                let how = if self.drum_stream(stream) {
                    Unshown::Drums
                } else {
                    Unshown::Assembly
                };
                let detail = explain::not_shown(name, how);
                self.tell("asm.unreferenced", Some(name), None, detail);
            }
        }
        // References and coverage.
        let labels: Vec<&str> = score.measures.iter().map(|m| m.label.as_str()).collect();
        let mut by_label: HashMap<&str, Vec<&ariolos_score::model::Measure>> = HashMap::new();
        for m in &score.measures {
            by_label.entry(m.label.as_str()).or_default().push(m);
        }
        for (name, stream, refs) in &sequences {
            let before = self.errors.len();
            let mut seen = HashSet::new();
            let mut prev: Option<u64> = None;
            for l in refs {
                let at = format!("{stream}.{l}");
                let exists = by_label
                    .get(*l)
                    .is_some_and(|ms| ms.iter().any(|m| m.bars.contains_key(*stream)));
                if !exists {
                    let line = self.reference_line(&at);
                    self.tell(
                        "asm.undefined",
                        Some(&at),
                        line,
                        explain::undefined(&at, ""),
                    );
                }
                let v = label_value(l);
                let again = !seen.insert(*l);
                if again || matches!((prev, v), (Some(p), Some(v)) if v <= p) {
                    let detail = explain::out_of_order(stream, l, again);
                    self.tell("asm.order", Some(name), None, detail);
                }
                prev = v.or(prev);
            }
            if *refs != labels {
                let has = |l: &str| {
                    by_label
                        .get(l)
                        .is_some_and(|ms| ms.iter().any(|m| m.bars.contains_key(*stream)))
                };
                let missing: Vec<&str> = labels
                    .iter()
                    .copied()
                    .filter(|l| !seen.contains(l) && has(l))
                    .collect();
                // Bars the stream does not have either: the text of the first of them.
                let absent = score
                    .measures
                    .iter()
                    .find(|m| !m.bars.contains_key(*stream))
                    .filter(|_| missing.is_empty());
                let detail = match absent {
                    Some(m) => self.no_bar(stream, m),
                    None => explain::left_out(name, stream, &missing),
                };
                self.tell("asm.coverage", Some(name), None, detail);
            }
            for meas in &score.measures {
                let at = format!("{stream}.{}", meas.label);
                if !meas.bars.contains_key(*stream) {
                    let detail = self.no_bar(stream, meas);
                    let line = meas
                        .bars
                        .keys()
                        .find_map(|s| self.defs.get(&format!("{s}.{}", meas.label)).copied());
                    self.tell("asm.coverage", Some(&at), line, detail);
                } else if !seen.contains(meas.label.as_str()) {
                    let detail = explain::not_shown(&at, Unshown::Bar);
                    self.tell("asm.unreferenced", Some(&at), None, detail);
                }
            }
            if self.errors.len() != before {
                dirty.insert(name);
            }
        }
        let first_stream = score.streams.first().map(String::as_str);
        // The tempo and marks of the first assembly, each with the references before it, and
        // the meters the heads give.
        let lead = first_stream.and_then(|st| by_stream.get(st)).copied();
        let mut lead_marks: HashSet<(u8, usize)> = HashSet::new();
        let mut meter: Option<(i128, i128)> = None;
        for (name, _, items) in &flat {
            let mut before = 0;
            for it in items {
                match it {
                    Asm::Ref(..) => before += 1,
                    Asm::Attr(r @ (RANK_TEMPO | RANK_MARK), _) if Some(*name) == lead => {
                        lead_marks.insert((*r, before));
                    }
                    Asm::Attr(RANK_TIME, it) => meter = meter.or_else(|| written_time(it)),
                    _ => {}
                }
            }
        }
        let lead = Lead {
            name: lead,
            marks: lead_marks,
            meter,
        };
        let mut skeletons: Vec<(&str, Skeleton)> = Vec::new();
        for (name, raw, items) in &flat {
            let s = shown.get(*name).cloned().unwrap_or_default();
            let first = by_stream
                .iter()
                .find(|(_, n)| *n == name)
                .is_some_and(|(st, _)| Some(*st) == first_stream);
            let before = self.errors.len();
            self.repeat_shapes(raw, name, false);
            if shared_repeat_signs(raw) {
                let detail = bare_endings(raw);
                let what = Some("repeat:shared");
                self.tell_what("repeat.bounds", what, Some(name), None, detail);
            }
            let bare = bare_endings(raw);
            let skeleton = self.assembly(name, items, &s, first, &lead, bare.as_deref());
            if self.errors.len() == before && !dirty.contains(name) {
                skeletons.push((name, skeleton));
            }
        }
        // Streams of one staff give the same clef and key where both give one (`front.rs
        // measures` merges them per staff, at bar lines and, for clefs, inside the bar).
        let mut on_staff: BTreeMap<usize, Vec<StaffMarks<'_>>> = BTreeMap::new();
        for (name, _, items) in &flat {
            let Some(staff) = shown.get(*name).and_then(|s| s.staff) else {
                continue;
            };
            if dirty.contains(name) {
                continue;
            }
            let Some(stream) = by_stream.iter().find(|(_, n)| *n == name).map(|(s, _)| *s) else {
                continue;
            };
            let clefs = self.clef_marks(stream, items);
            let keys = key_marks(items);
            let ottavas = self.ottava_marks(stream, items);
            on_staff
                .entry(staff)
                .or_default()
                .push((stream, clefs, keys, ottavas));
        }
        for streams in on_staff.values() {
            let clefs: Vec<(&str, &[ClefMark])> = streams
                .iter()
                .map(|(s, c, _, _)| (*s, c.as_slice()))
                .collect();
            let keys: Vec<(&str, &[ClefMark])> = streams
                .iter()
                .map(|(s, _, k, _)| (*s, k.as_slice()))
                .collect();
            let ottavas: Vec<(&str, &[ClefMark])> = streams
                .iter()
                .map(|(s, _, _, o)| (*s, o.as_slice()))
                .collect();
            for (at, code) in differing(&clefs, "clef.differs")
                .into_iter()
                .chain(differing(&keys, "key.differs"))
                .chain(differing(&ottavas, "ottava.differs"))
            {
                self.error(code, Some(&at));
            }
        }
        // One tempo at a moment: streams that write one there write the same, and no stream
        // writes two (`front.rs measures` refuses different tempos at one moment, and one
        // after a bar's last note meets the next bar's tempo).
        let mut tempos: Vec<(&str, Vec<TempoMark>)> = Vec::new();
        for (name, _, items) in &flat {
            if dirty.contains(name) {
                continue;
            }
            if let Some(stream) = by_stream.iter().find(|(_, n)| *n == name).map(|(s, _)| *s) {
                let marks = self.tempo_marks(stream, items);
                tempos.push((stream, marks));
            }
        }
        // In score order, so the place named is the later stream's.
        tempos.sort_by_key(|(stream, _)| score.streams.iter().position(|s| s == stream));
        for at in tempo_conflicts(&tempos) {
            self.error("tempo.differs", Some(&at));
        }
        // Bar marks: the front reads them from the first stream; another stream writes none at
        // a bar line or the same ones as the first there, in the same order, the marks ending
        // the bar before and those starting the bar after each compared apart (`front.rs
        // bar_marks`).
        let first_name = first_stream.and_then(|st| by_stream.get(st)).copied();
        if let Some((_, first)) = skeletons.iter().find(|(n, _)| Some(*n) == first_name) {
            let at = |marks: &[(usize, bool, String)], slot: (usize, bool)| -> Vec<String> {
                marks
                    .iter()
                    .filter(|m| (m.0, m.1) == slot)
                    .map(|m| m.2.clone())
                    .collect()
            };
            for (name, sk) in skeletons.iter().filter(|(n, _)| Some(*n) != first_name) {
                let mut slots: Vec<(usize, bool)> = sk.marks.iter().map(|m| (m.0, m.1)).collect();
                slots.sort_unstable();
                slots.dedup();
                let differs = slots
                    .iter()
                    .find(|&&slot| at(&sk.marks, slot) != at(&first.marks, slot));
                // `what`: the command word of this stream's first mark there.
                let word = differs.and_then(|&slot| {
                    let text = &sk.marks.iter().find(|m| (m.0, m.1) == slot)?.2;
                    text.split_whitespace().next().map(str::to_string)
                });
                if let Some(word) = word {
                    self.error_what("mark.differs", &word, name);
                }
            }
        }
        // The same repeats, `\time` and `\bar` in every assembly; `\key` changes at the same
        // references in every one that writes keys (drums, the pedal stream and a timpani staff
        // without a `\key` write none, as `heads` places them).
        if let Some((lead, first)) = skeletons.first().cloned() {
            let keys0 = skeletons.iter().find_map(|(_, s)| s.keys.clone());
            for (name, s) in &skeletons[1..] {
                if s.repeats != first.repeats {
                    let detail = explain::repeats_differ(name, lead);
                    self.tell("asm.order", Some(name), None, detail);
                }
                let keys_differ = s.keys.is_some() && s.keys != keys0;
                if s.changes != first.changes || keys_differ {
                    let detail = explain::changes_differ(name, lead);
                    self.tell("bar.placement", Some(name), None, detail);
                }
            }
        }
        for stream in &score.streams {
            if !by_stream.contains_key(stream.as_str()) {
                // An assembly that mixes streams is left out as a whole.
                let mixed = flat.iter().find(|(_, _, items)| {
                    items
                        .iter()
                        .any(|i| matches!(i, Asm::Ref(s, _) if s == stream))
                });
                let detail = match mixed {
                    Some((name, _, _)) => Some(format!("The bars of {stream} are not checked, because the assembly {name} also references bars of another stream. Correct that reference first.")),
                    None => explain::not_shown(stream, Unshown::Stream),
                };
                self.tell("asm.unreferenced", Some(stream), None, detail);
            }
        }
    }

    /// The message for `stream`, which lacks a bar of the measure `meas`.
    fn no_bar(&self, stream: &str, meas: &m::Measure) -> Option<String> {
        let others: Vec<&str> = meas.bars.keys().map(String::as_str).collect();
        let first = others.first()?;
        let line = self.defs.get(&format!("{first}.{}", meas.label)).copied();
        explain::no_bar(stream, &meas.label, &others, line)
    }

    /// One assembly's shape (`asm.shape`, `bar.placement`); returns its repeat skeleton and
    /// the changes every assembly must share.
    fn assembly(
        &mut self,
        name: &str,
        items: &[Asm<'a>],
        s: &Shown,
        first: bool,
        lead: &Lead<'_>,
        bare_ending: Option<&str>,
    ) -> Skeleton {
        let drum_bars = items
            .iter()
            .find_map(|i| match i {
                Asm::Ref(stream, _) => Some(*stream),
                _ => None,
            })
            .is_some_and(|stream| self.drum_stream(stream));
        // The message of a command that could not be read, while its rest follows.
        let mut unfinished: Option<(Option<u32>, String)> = None;
        let refs = items.iter().filter(|i| matches!(i, Asm::Ref(..))).count();
        let mut skeleton = String::new();
        let mut changes = String::new();
        let mut keys = String::new();
        let mut seen_ref = 0usize;
        let mut rank = 0u8;
        let mut head: HashSet<u8> = HashSet::new();
        let mut expect_check = false;
        let mut last_ref = ("", "");
        // Bar marks with the number of references before them, in source order.
        let mut marks: Vec<(usize, BarMarkKind, String)> = Vec::new();
        // The references before each `\bar "||"`, and before each rehearsal mark (`true`) or
        // section label.
        let mut doubles: Vec<usize> = Vec::new();
        let mut mark_kinds: Vec<(usize, bool)> = Vec::new();
        let unpitched = s.drum || s.pedal;
        // A timpani staff may hold no key at all; then it has no key changes to
        // share either.
        let keyless =
            unpitched || s.timpani && !items.iter().any(|i| matches!(i, Asm::Attr(RANK_KEY, _)));
        for it in items {
            if expect_check && !matches!(it, Asm::Comment) {
                expect_check = false;
                if !matches!(it, Asm::Check) {
                    let ending = bare_ending.filter(|_| matches!(it, Asm::Alt | Asm::Close));
                    let detail = match ending {
                        Some(text) => Some(text.to_string()),
                        None => explain::no_check(last_ref.0, last_ref.1),
                    };
                    self.tell("asm.shape", Some(name), None, detail);
                }
            }
            if !matches!(it, Asm::Other(_) | Asm::Comment | Asm::Check) {
                unfinished = None;
            }
            match it {
                Asm::Ref(stream, label) => {
                    last_ref = (*stream, *label);
                    seen_ref += 1;
                    expect_check = true;
                }
                Asm::Check | Asm::Comment => {}
                Asm::Open(kind, count) => {
                    skeleton.push_str(&format!("[{seen_ref}:{kind}:{count:?}"));
                }
                Asm::Alt => skeleton.push_str(&format!("|{seen_ref}")),
                Asm::Close => skeleton.push_str(&format!("]{seen_ref}")),
                Asm::Attr(r, item) => {
                    let r = *r;
                    self.attr_tier(item, name);
                    if seen_ref == 0 {
                        // The head, in order, each once.
                        if r == RANK_BAR || r <= rank && !head.is_empty() || !head.insert(r) {
                            self.error("asm.shape", Some(name));
                        }
                        rank = rank.max(r);
                    } else if r == RANK_VOICE
                        || r == RANK_PARTIAL
                        || seen_ref == refs && r != RANK_BAR
                    {
                        // Voice roles and `\partial` only in the head; nothing but the end bar
                        // line after the last reference.
                        self.error("asm.shape", Some(name));
                    }
                    if matches!(r, RANK_TEMPO | RANK_MARK) && !first {
                        let word = if r == RANK_TEMPO { r"\tempo" } else { "A mark" };
                        let has = lead.marks.contains(&(r, seen_ref));
                        let detail = match lead.name {
                            Some(l) => explain::first_only(word, name, l, has),
                            None => Some(format!("{word} cannot be checked here while an assembly of this score is wrong. Correct the bar references first.")),
                        };
                        self.tell("bar.placement", Some(name), None, detail);
                    }
                    if let Item::Barline(b) = item {
                        if b.value.trim_matches('"') == "||" {
                            doubles.push(seen_ref);
                        }
                    }
                    // `\mark \default` or `\sectionLabel` at a bar line, not both (the head
                    // takes one, `asm.shape`; `heads.rs` as `mark:one` too).
                    if r == RANK_MARK && seen_ref > 0 {
                        let rehearsal =
                            !matches!(item, Item::Verbatim(v) if v.kind == "section_label");
                        if mark_kinds.contains(&(seen_ref, !rehearsal)) {
                            self.error_what("mark.differs", "mark:one", name);
                        }
                        mark_kinds.push((seen_ref, rehearsal));
                    }
                    match r {
                        RANK_TIME | RANK_BAR | RANK_PARTIAL => {
                            changes.push_str(&format!("{seen_ref}{}", attr_text(item)))
                        }
                        RANK_KEY if seen_ref > 0 && !keyless => {
                            keys.push_str(&format!("{seen_ref}k"))
                        }
                        _ => {}
                    }
                    if unpitched && matches!(r, RANK_KEY) && s.pedal {
                        self.error("asm.shape", Some(name));
                    }
                    if s.pedal && r == RANK_CLEF {
                        self.error("asm.shape", Some(name));
                    }
                    // A drum staff takes no clef but percussion, and no key.
                    if s.drum && !s.pedal && (r == RANK_KEY || r == RANK_CLEF && !percussion(item))
                    {
                        self.error("meaning.notation", Some(name));
                    }
                }
                Asm::Ottava(o) => {
                    self.ottava_level(o.value, name);
                    if s.drum {
                        self.error("meaning.notation", Some(name));
                    }
                    // An explicit close can follow the last reference; a new level cannot.
                    if seen_ref == refs && o.value != 0 {
                        self.error("asm.shape", Some(name));
                    }
                }
                Asm::Other(Item::Command(c)) if c.name == "fine" => {
                    marks.push((seen_ref, BarMarkKind::Fine, r"\fine".to_string()));
                }
                Asm::Other(Item::Verbatim(v)) if is_bar_mark(&v.kind) => match bar_mark_of(v) {
                    Ok(kind) => {
                        let text = v.lily.split_whitespace().collect::<Vec<_>>().join(" ");
                        marks.push((seen_ref, kind, text));
                    }
                    Err((code, what)) => {
                        self.push_what(false, code, what.as_deref(), Some(name), None)
                    }
                },
                Asm::Other(Item::Command(c))
                    if matches!(c.name.as_str(), "autoBeamOff" | "autoBeamOn") => {}
                Asm::Other(Item::Command(c)) => {
                    let before = self.errors.len();
                    self.command(&c.name, name);
                    let word = format!("\\{}", c.name);
                    unfinished = explain::form(&word).and_then(|text| {
                        let line = self.errors.get(before)?.line;
                        Some((line, text.to_string()))
                    });
                }
                Asm::Other(Item::Verbatim(v)) => {
                    let before = self.errors.len();
                    self.verbatim(v, name, false);
                    let word = v.lily.split_whitespace().next().unwrap_or("");
                    let pushed = self.errors.get_mut(before);
                    if explain::form(word).is_some() || word == r"\key" {
                        unfinished = pushed.and_then(|i| {
                            let text = crate::report::message(i)?;
                            Some((i.line, text))
                        });
                    } else if let (Some((line, text)), Some(issue)) = (&unfinished, pushed) {
                        issue.line = *line;
                        issue.detail = Some(text.clone());
                    }
                }
                Asm::Other(it) => {
                    if let Some((line, text)) = unfinished.clone() {
                        self.tell("asm.shape", Some(name), line, Some(text));
                        continue;
                    }
                    let detail = match it {
                        Item::Ref(r) if !self.broken_key_in(name) => {
                            let line = self.reference_line(&r.name);
                            let detail = match self.with_digits(&r.name) {
                                Some(written) => explain::bad_name(&written, &self.score.streams),
                                None => explain::variable_in_assembly(&r.name, name),
                            };
                            self.tell("asm.shape", Some(name), line, detail);
                            continue;
                        }
                        Item::Note(_) => self.key_without_mode(name),
                        _ => None,
                    };
                    let (line, detail) = detail.unzip();
                    self.tell("asm.shape", Some(name), line, detail);
                }
            }
        }
        if expect_check {
            let detail = explain::no_check(last_ref.0, last_ref.1);
            self.tell("asm.shape", Some(name), None, detail);
        }
        self.bar_marks(name, &marks, refs, first);
        // `\fine` draws the final bar line (LilyPond: an explicit `\bar` there wins): with a
        // `\bar "||"` at its bar line the page and the MusicXML would disagree.
        let fine_on_double = marks
            .iter()
            .any(|m| m.1 == BarMarkKind::Fine && doubles.contains(&m.0));
        if fine_on_double {
            self.error_what("mark.differs", "fine:bar", name);
        }
        // `\partial` in the head, no longer than the bar of the head's `\time`.
        let head_time = items
            .iter()
            .take_while(|i| !matches!(i, Asm::Ref(..)))
            .find_map(|i| match i {
                Asm::Attr(RANK_TIME, t) => time_fraction(t),
                _ => None,
            });
        let partial = items.iter().find_map(|i| match i {
            Asm::Attr(RANK_PARTIAL, Item::Partial(p)) => dur_value(&p.dur),
            _ => None,
        });
        if let (Some(t), Some(p)) = (head_time, partial) {
            if p > t || p.is_zero() {
                self.error("pickup", Some(name));
            }
        }
        if s.midi.as_deref() == Some("contrabass") {
            let clef = items.iter().find_map(|i| match i {
                Asm::Attr(_, Item::Clef(c)) => Some(c.value.trim_matches('"')),
                _ => None,
            });
            if clef != Some("bass_8") {
                self.warn("clef.octave", Some(name));
            }
        }
        let needs_clef = !s.pedal && !s.drum;
        // A `\key` with an unknown mode is refused as such, not as a missing key.
        let needs_key = !s.pedal && !s.drum && !s.timpani && !self.broken_key_in(name);
        let missing: Vec<&str> = [
            (needs_clef, RANK_CLEF, r"\clef"),
            (needs_key, RANK_KEY, r"\key"),
            (true, RANK_TIME, r"\time"),
        ]
        .into_iter()
        .filter(|(needed, rank, _)| *needed && !head.contains(rank))
        .map(|(_, _, word)| word)
        .collect();
        if !missing.is_empty() {
            // One that stands there and cannot be read is no missing one.
            let toks = &self.toks[self.span(name)];
            let head = toks
                .iter()
                .take_while(|t| !(t.kind == Kind::Reference && t.name().contains('.')));
            let mut words: Vec<&str> = head.map(|t| t.text.as_str()).collect();
            words.retain(|w| missing.contains(w));
            let absent: Vec<&str> = missing
                .iter()
                .copied()
                .filter(|w| !words.contains(w))
                .collect();
            let missing = if absent.is_empty() { missing } else { absent };
            let unread = words.first().filter(|_| missing.contains(&words[0]));
            let detail = if drum_bars && !s.drum {
                explain::drums_on_staff(name)
            } else if let Some(word) = unread {
                explain::head_unread(name, word)
            } else {
                (needs_clef && needs_key)
                    .then(|| explain::no_head(name, &missing, lead.meter))
                    .flatten()
            };
            self.tell("asm.shape", Some(name), None, detail);
        }
        Skeleton {
            repeats: skeleton,
            changes,
            keys: (!keyless).then_some(keys),
            marks: marks
                .into_iter()
                .map(|(slot, kind, text)| (slot, kind.at_end(), text))
                .collect(),
        }
    }

    /// The bar marks of one assembly, by the number of references before each: one at the end
    /// of a bar (`\textEndMark`, `\jump`, `\fine`, `\codaMark`) after a reference, one at
    /// the start of a bar (`\textMark`, `\segnoMark`) before one (`bar.placement`
    /// `mark:edge`; LilyPond prints neither elsewhere); one `\jump`, `\fine`, `\segnoMark`
    /// and `\codaMark` at a bar line (`mark.differs`; LilyPond keeps one). In the first
    /// stream, which the front reads them from, at most two segno and two coda signs, counted
    /// as `front.rs bar_marks` counts them: `\default` is one more than the sign before
    /// (`music.unsupported`).
    fn bar_marks(
        &mut self,
        name: &str,
        marks: &[(usize, BarMarkKind, String)],
        refs: usize,
        first: bool,
    ) {
        let (mut segno, mut coda) = (0u32, 0u32);
        for (i, &(slot, kind, _)) in marks.iter().enumerate() {
            let word = kind.word();
            if kind.at_end() && slot == 0 || !kind.at_end() && slot == refs {
                self.error_what("bar.placement", "mark:edge", name);
            }
            let twice = marks[..i].iter().any(|&(s, k, _)| {
                s == slot
                    && kind.once()
                    && std::mem::discriminant(&k) == std::mem::discriminant(&kind)
            });
            if twice {
                self.error_what("mark.differs", word, name);
            }
            if !first {
                continue;
            }
            let (counter, third) = match kind {
                BarMarkKind::Segno(_) => (&mut segno, "segno:third"),
                BarMarkKind::Coda(_) => (&mut coda, "coda:third"),
                _ => continue,
            };
            let (BarMarkKind::Segno(n) | BarMarkKind::Coda(n)) = kind else {
                continue;
            };
            let count = n.unwrap_or(*counter + 1);
            if count > 2 {
                self.error_what("music.unsupported", third, name);
            }
            *counter = count;
        }
    }

    /// Tiers of a typed directive (clef, key, time, tempo, mark, bar line).
    fn attr_tier(&mut self, it: &Item, at: &str) {
        match it {
            Item::Clef(c) => {
                let name = c.value.trim_matches('"');
                if !ENGRAVED_CLEFS.contains(&name) {
                    // LilyPond's other spellings too: the importer writes the strict name.
                    self.error_what("clef.unknown", name, at);
                }
            }
            Item::Key(k) => {
                if k.tonic.alter.halves() % 2 != 0 {
                    self.error_what("music.unsupported", &pitch_what(&k.tonic), at);
                } else if !V1_MODES.contains(&k.mode.as_str()) {
                    self.error_what("music.unsupported", "key:mode", at);
                } else if !ariolos_engrave::key_fifths(k).is_some_and(|f| (-7..=7).contains(&f)) {
                    self.error_what("music.unsupported", "key:accidentals", at);
                }
            }
            Item::Time(_) if !time_item_readable(it) => {
                self.error_what("music.unsupported", "time:form", at);
            }
            Item::Tempo(t) => {
                let values = t.bpm.as_ref().map(|b| b.values());
                let plain_unit = t.unit.as_ref().is_some_and(|u| {
                    u.scale.is_none() && !matches!(u.base, m::Base::Longa | m::Base::Maxima)
                });
                // A number or a range, the lower number first, with or without a text; a text
                // alone that holds a word (`front.rs tempo`).
                let word = t.text.as_deref().is_some_and(|w| !w.trim().is_empty());
                match (plain_unit, values) {
                    _ if t.text_lily.is_some() => self.error_what("L1.syntax", "tempo:markup", at),
                    (true, Some(&[b])) if b > 0 => {}
                    (true, Some(&[a, b])) if a > 0 && a < b => {}
                    (true, Some(&[a, b])) if a > 0 && b > 0 => {
                        self.error_what("music.unsupported", "tempo:reversed", at);
                    }
                    (false, None) if t.unit.is_none() && word => {}
                    _ => self.error_what("music.unsupported", "tempo:form", at),
                }
            }
            Item::Barline(b) if !V1_BARLINES.contains(&b.value.as_str()) => {
                self.error_what("L1.syntax", "bar:string", at);
            }
            Item::Verbatim(v) if v.kind == "section_label" => {
                let body = v.lily.trim().strip_prefix("\\sectionLabel").unwrap_or("");
                if !plain_string(body) {
                    self.error_what("L1.syntax", "label:string", at);
                }
            }
            Item::Verbatim(v)
                if matches!(v.kind.as_str(), "time" | "time_grouping")
                    && !time_item_readable(it) =>
            {
                self.error_what("music.unsupported", "time:form", at);
            }
            Item::Verbatim(v) => self.verbatim(v, at, false),
            _ => {}
        }
    }

    /// The repeats of an assembly as the front reads them (`front.rs asm_items`):
    /// `\repeat volta` with a count from 2 to 999 (`repeat.kind`, `repeat.volta`), a body of bar
    /// references (an empty one is `asm.shape`), at most as many endings as the count, each
    /// holding bar references (`repeat.alternative`), and no `\bar` at the end of a body or an
    /// ending, where the repeat sign takes its place (`repeat.bounds`). A repeat with endings
    /// inside an ending of another repeat with endings (`in_ending`, at any depth) is
    /// `repeat.alternative` with the fix key `alternative:nested`: its brackets would stand
    /// inside the outer bracket, and a bar line of the MusicXML export holds one ending, so the
    /// export could not close both. In the repeated music of a repeat with endings it is drawn:
    /// its endings come before the outer ones, a row below them.
    ///
    /// Two repeats never share a sign (`repeat.bounds` with the fix key `repeat:shared`, checked
    /// by [`shared_repeat_signs`] for the whole assembly): a bar line holds one start sign and
    /// one closing sign, so an inner repeat that starts on the first bar of the repeat around
    /// it, or closes where that one closes, would print one sign for two, which the MusicXML
    /// export and the playback read as one repeat.
    fn repeat_shapes(&mut self, items: &[Item], name: &str, in_ending: bool) {
        for it in items {
            match it {
                Item::Seq(g) => self.repeat_shapes(&g.items, name, in_ending),
                Item::Repeat(r) => {
                    if r.kind != "volta" {
                        self.error_what("repeat.kind", &r.kind, name);
                        continue;
                    }
                    if !r.count.is_some_and(|c| (2..=999).contains(&c)) {
                        self.error("repeat.volta", Some(name));
                    }
                    let body = std::slice::from_ref(&*r.music);
                    let alts = r.alternatives.as_deref().unwrap_or(&[]);
                    let bare = bare_endings(std::slice::from_ref(it));
                    if bar_refs_in(body) == 0 {
                        let code = if r.alternatives.is_some() {
                            "repeat.alternative"
                        } else {
                            "asm.shape"
                        };
                        self.error(code, Some(name));
                    } else if alts
                        .iter()
                        .any(|a| bar_refs_in(std::slice::from_ref(a)) == 0)
                        || r.count.is_some_and(|c| alts.len() as i64 > c)
                    {
                        self.tell("repeat.alternative", Some(name), None, bare);
                    }
                    if ends_in_bar_line(body)
                        || alts
                            .iter()
                            .any(|a| ends_in_bar_line(std::slice::from_ref(a)))
                    {
                        self.error_what("repeat.bounds", "\\bar", name);
                    }
                    let endings = !alts.is_empty();
                    if endings && in_ending {
                        self.error_what("repeat.alternative", "alternative:nested", name);
                    }
                    self.repeat_shapes(body, name, in_ending);
                    for a in alts {
                        self.repeat_shapes(std::slice::from_ref(a), name, in_ending || endings);
                    }
                }
                _ => {}
            }
        }
    }

    /// The clefs an assembly gives its staff, keyed as the front merges them: (bar label,
    /// onset in the bar). A clef in the head or at a bar line stands at onset 0 of the next
    /// bar, a clef inside a bar at its onset, one after a bar's last note at onset 0 of the
    /// next bar.
    fn clef_marks(&mut self, stream: &str, items: &[Asm<'a>]) -> Vec<ClefMark> {
        self.staff_state_marks(stream, items, false)
    }

    fn ottava_level(&mut self, value: i64, at: &str) {
        if !(-2..=2).contains(&value) {
            self.error("ottava.level", Some(at));
        }
    }

    /// Staff changes at the exact written moment, including remaining grace duration.
    fn ottava_marks(&mut self, stream: &str, items: &[Asm<'a>]) -> Vec<ClefMark> {
        self.staff_state_marks(stream, items, true)
    }

    fn staff_state_marks(
        &mut self,
        stream: &str,
        items: &[Asm<'a>],
        ottava: bool,
    ) -> Vec<ClefMark> {
        let mut out = Vec::new();
        let mut pending = Vec::new();
        let pick = |it: &Item| match it {
            Item::Ottava(o) if ottava => Some(o.value.to_string()),
            Item::Clef(c) if !ottava => Some(c.value.trim_matches('"').to_string()),
            _ => None,
        };
        for it in items {
            match it {
                Asm::Ottava(o) if ottava => pending.push(o.value.to_string()),
                Asm::Attr(RANK_CLEF, Item::Clef(c)) if !ottava => {
                    pending.push(c.value.trim_matches('"').to_string())
                }
                Asm::Ref(_, label) => {
                    let bar = self
                        .score
                        .measures
                        .iter()
                        .find(|m| m.label == *label)
                        .and_then(|m| m.bars.get(stream));
                    let Some(Bar::Structured(b)) = bar else {
                        continue;
                    };
                    let Some((end, first_grace, changes)) = staff_state_onsets(&b.items, &pick)
                    else {
                        continue;
                    };
                    for value in pending.drain(..) {
                        out.push((
                            label.to_string(),
                            Frac::ZERO,
                            std::cmp::Reverse(first_grace),
                            value,
                        ));
                    }
                    let latest: BTreeMap<_, _> = changes
                        .into_iter()
                        .map(|(t, grace, branch, value)| {
                            ((t, std::cmp::Reverse(grace), branch), value)
                        })
                        .collect();
                    let mut seen = BTreeMap::new();
                    for ((t, grace, _), value) in latest {
                        if seen
                            .insert((t, grace), value.clone())
                            .is_some_and(|other| other != value)
                        {
                            self.error(
                                if ottava {
                                    "ottava.differs"
                                } else {
                                    "clef.differs"
                                },
                                Some(&format!("{stream}.{label}")),
                            );
                        }
                    }
                    for ((t, grace), value) in seen {
                        if t == end && grace.0.is_zero() {
                            pending.push(value);
                        } else {
                            out.push((label.to_string(), t, grace, value));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The tempos an assembly and its bars give, keyed as [`Checker::clef_marks`] keys clefs:
    /// one in the head or at a bar line, and one after a bar's last note, at onset 0 of the
    /// next bar; one inside a bar at its onset (a drum bar with voices as the front reads it).
    fn tempo_marks(&mut self, stream: &str, items: &[Asm<'a>]) -> Vec<TempoMark> {
        let mut out = Vec::new();
        // (value, the bar it is written in; none: the assembly)
        let mut pending: Vec<(String, Option<String>)> = Vec::new();
        for it in items {
            match it {
                Asm::Attr(RANK_TEMPO, item @ Item::Tempo(_)) => {
                    pending.extend(tempo_value(item).map(|v| (v, None)));
                }
                Asm::Ref(_, label) => {
                    for (t, written) in pending.drain(..) {
                        let at = written.unwrap_or_else(|| label.to_string());
                        out.push((label.to_string(), Frac::ZERO, t, at));
                    }
                    let bar = self
                        .score
                        .measures
                        .iter()
                        .find(|m| m.label == *label)
                        .and_then(|m| m.bars.get(stream));
                    let drum: Vec<Item>;
                    let music: &[Item] = match bar {
                        Some(Bar::Structured(b)) => &b.items,
                        Some(Bar::TextOnly(_)) => match self.drum_bar_music(stream, label) {
                            Some(items) => {
                                drum = items;
                                &drum
                            }
                            None => continue,
                        },
                        None => continue,
                    };
                    let mut mids = Vec::new();
                    let Some(end) =
                        attr_onsets(music, Frac::ZERO, Frac::int(1), &tempo_value, &mut mids)
                    else {
                        continue;
                    };
                    for (t, v) in mids {
                        if t == end {
                            pending.push((v, Some(label.to_string())));
                        } else {
                            out.push((label.to_string(), t, v, label.to_string()));
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    // ---- bars ------------------------------------------------------------------------------------------

    fn bars(&mut self, shown: &HashMap<String, Shown>) {
        let score = self.score;
        // Per stream: its assembly's meter before each reference, and its role.
        let mut meters: HashMap<&str, HashMap<&str, Meter>> = HashMap::new();
        // The bars whose length a `\partial` gives.
        let mut partials: HashSet<String> = HashSet::new();
        let mut roles: HashSet<&str> = HashSet::new();
        #[derive(Default)]
        struct StaffRoles<'a> {
            voices: Vec<(&'a str, &'a str)>,
            explicit: Vec<&'a str>,
        }
        let mut staff_roles: BTreeMap<usize, StaffRoles> = BTreeMap::new();
        let mut pedals: HashSet<&str> = HashSet::new();
        let mut drums: HashSet<&str> = HashSet::new();
        // Per stream, when it may change staff: its own staff and the other one.
        let mut pairs: HashMap<&str, StaffPair> = HashMap::new();
        let sung = self.sung_assemblies();
        for (name, (kind, value)) in &self.vars {
            if *kind != VarKind::Assembly {
                continue;
            }
            let g = match value {
                Item::Seq(g) => g,
                Item::Mode(md) => match &*md.music {
                    Item::Seq(g) => g,
                    _ => continue,
                },
                _ => continue,
            };
            let mut flat = Vec::new();
            flatten(&g.items, &mut flat);
            let mut meter = Meter {
                name,
                bar: Frac::int(1),
                written: None,
                possible: true,
            };
            let mut partial: Option<Frac> = None;
            let mut stream = None;
            let mut lengths = HashMap::new();
            for it in &flat {
                match it {
                    Asm::Attr(RANK_TIME, it) => {
                        meter.bar = time_fraction(it).unwrap_or(meter.bar);
                        meter.written = written_time(it).or(meter.written);
                        meter.possible = time_item_readable(it);
                    }
                    Asm::Attr(_, Item::Partial(p)) => partial = dur_value(&p.dur),
                    Asm::Attr(_, Item::Command(c)) if voice_role(&c.name) => {}
                    Asm::Ref(s, l) => {
                        stream = Some(*s);
                        if partial.is_some() {
                            partials.insert(format!("{s}.{l}"));
                        }
                        let mut meter = meter;
                        meter.bar = partial.take().unwrap_or(meter.bar);
                        lengths.insert(*l, meter);
                    }
                    _ => {}
                }
            }
            if let Some(s) = stream {
                let role = flat.iter().find_map(|i| match i {
                    Asm::Attr(_, Item::Command(c)) if voice_role(&c.name) => Some(c.name.as_str()),
                    _ => None,
                });
                if role.is_some() {
                    roles.insert(s);
                }
                if let Some(staff) = shown.get(*name).filter(|v| !v.pedal).and_then(|v| v.staff) {
                    let entry = staff_roles.entry(staff).or_default();
                    entry.voices.push((name, s));
                    entry.explicit.extend(role);
                }
                if let Some(pair) = shown.get(*name).and_then(|x| self.staff_pair(x)) {
                    if !sung.iter().any(|a| a == name) {
                        pairs.insert(s, pair);
                    }
                }
                if shown.get(*name).is_some_and(|x| x.pedal) {
                    pedals.insert(s);
                }
                if shown.get(*name).is_some_and(|x| x.drum) {
                    drums.insert(s);
                }
                meters.insert(s, lengths);
            }
        }
        for staff in staff_roles.values_mut().filter(|s| s.voices.len() > 1) {
            staff.explicit.sort_unstable();
            staff.explicit.dedup();
            if staff.voices.len() > 4
                || (!staff.explicit.is_empty() && staff.explicit.len() != staff.voices.len())
            {
                self.error_what("asm.shape", "voices:roles", staff.voices[0].0);
            } else {
                roles.extend(staff.voices.iter().map(|(_, stream)| *stream));
            }
        }
        // The last bar of each stream: a change after its last note has no bar to act on.
        let mut last: HashMap<&str, &str> = HashMap::new();
        for meas in &score.measures {
            for stream in meas.bars.keys() {
                last.insert(stream.as_str(), meas.label.as_str());
            }
        }
        // An assembly with its `\time`, for one that gives none.
        let timed_by = meters
            .values()
            .flat_map(HashMap::values)
            .filter_map(|m| Some((m.name, m.written?)))
            .min();
        for meas in &score.measures {
            // The staves a stream of the other staff plays on in this measure.
            let visited: HashSet<usize> = meas
                .bars
                .iter()
                .filter_map(|(stream, bar)| match bar {
                    Bar::Structured(b) => pairs.get(stream.as_str()).filter(|p| p.leaves(&b.items)),
                    Bar::TextOnly(_) => None,
                })
                .map(|p| p.other.0)
                .collect();
            for (stream, bar) in &meas.bars {
                let at = format!("{stream}.{}", meas.label);
                let pair = pairs.get(stream.as_str());
                let drum = drums.contains(stream.as_str());
                let pedal = pedals.contains(stream.as_str());
                let read: Vec<Item>;
                let (items, b) = match bar {
                    Bar::Structured(b) => {
                        let mut w = BarWalk::new(&at, drum, b.mode.is_some(), pedal);
                        w.staves = pair;
                        self.bar_items(&b.items, &mut w, 0);
                        if let Some(p) = pair.filter(|_| w.away) {
                            let detail = explain::staff_return(&p.own.1, &p.other.1);
                            self.tell("staff.change", Some(&at), None, Some(detail));
                        }
                        (b.items.as_slice(), Some(b))
                    }
                    // A drum bar with voices the front reads: its notes as the front reads
                    // them (any other text-only bar is `L3.text_only`, from `findings`).
                    Bar::TextOnly(c) => {
                        let readable = c.lily.trim_start().starts_with("\\drummode")
                            && ariolos_engrave::drum_bar_readable(&c.lily);
                        let music = readable
                            .then(|| self.drum_bar_music(stream, &meas.label))
                            .flatten();
                        let Some(music) = music else { continue };
                        read = music;
                        let mut w = BarWalk::new(&at, drum, true, pedal);
                        self.bar_items(&read, &mut w, 0);
                        (read.as_slice(), None)
                    }
                };
                self.beam_scope(items, &at, false);
                if last.get(stream.as_str()) == Some(&meas.label.as_str()) {
                    // After the last note, also inside a voice of `<< \\ >>`.
                    let pick = |it: &Item| match it {
                        Item::Clef(_) => Some("\\clef".to_string()),
                        Item::Tempo(_) => Some("\\tempo".to_string()),
                        Item::Ottava(o) if o.value != 0 => Some("\\ottava".to_string()),
                        _ => None,
                    };
                    let mut attrs = Vec::new();
                    if let Some(end) =
                        attr_onsets(items, Frac::ZERO, Frac::int(1), &pick, &mut attrs)
                    {
                        let mut tail: Vec<String> = attrs
                            .into_iter()
                            .filter(|(t, _)| *t == end)
                            .map(|(_, w)| w)
                            .collect();
                        tail.sort();
                        tail.dedup();
                        for what in tail {
                            self.error_what("bar.placement", &what, &at);
                        }
                    }
                }
                // `L1.bar_length`
                let expected = meters
                    .get(stream.as_str())
                    .and_then(|l| l.get(meas.label.as_str()))
                    .copied();
                let actual = items
                    .iter()
                    .try_fold(Frac::ZERO, |acc, it| acc.checked_add(item_length(it).ok()?));
                // A voice shorter than its group: LilyPond stops it there without a word, and
                // its missing notes would never be noticed.
                let short = short_voice(items);
                if let (Some(meter), Some(a)) = (expected, actual) {
                    if a != meter.bar {
                        let pickup = partials.contains(at.as_str());
                        let detail = self.length_message(
                            (stream, &meas.label),
                            items,
                            a,
                            &meter,
                            pickup,
                            timed_by,
                        );
                        self.tell("L1.bar_length", Some(&at), None, detail);
                    } else if let Some((voice, lasts, longest)) = short {
                        let detail = if self.length_unsure(&at) {
                            Some(explain::LENGTH_UNSURE.to_string())
                        } else {
                            explain::short_voice(voice, lasts, longest)
                        };
                        self.tell("L1.bar_length", Some(&at), None, detail);
                    }
                }
                let Some(b) = b else { continue };
                // `bar.rest`
                let pickup = meas.label == "0";
                let exempt = pickup
                    || roles.contains(stream.as_str())
                    || pedals.contains(stream.as_str())
                    || pair.is_some_and(|p| visited.contains(&p.own.0));
                if !exempt && !sounds(&b.items) {
                    let timed: Vec<&Item> = b.items.iter().filter(|i| timed(i)).collect();
                    if !(timed.len() == 1 && matches!(timed[0], Item::Mrest(_))) {
                        self.warn("bar.rest", Some(&at));
                    }
                }
            }
        }
    }

    /// Whether an error of the bar `at` makes its length uncertain: a note without a duration
    /// counts with the one before it, a mark before the duration as a note more.
    fn length_unsure(&self, at: &str) -> bool {
        self.parsed.findings.iter().any(|f| {
            f.location == at
                && (f.rule == "L1.duration"
                    || f.rule == "L1.syntax" && f.detail == "duration without a pitch")
        }) || self
            .errors
            .iter()
            .any(|i| i.code == "L2.verbatim" && i.at.as_deref() == Some(at))
    }

    /// The message for the bar `stream.label` with the notes `items`, which lasts `actual`
    /// under `meter`.
    fn length_message(
        &self,
        (stream, label): (&str, &str),
        items: &[Item],
        actual: Frac,
        meter: &Meter,
        pickup: bool,
        timed_by: Option<(&str, (i128, i128))>,
    ) -> Option<String> {
        if self.length_unsure(&format!("{stream}.{label}")) {
            return Some(explain::LENGTH_UNSURE.to_string());
        }
        let expected = meter.bar;
        if pickup {
            let zero = self.score.measures.iter().any(|m| m.label == "0");
            if label != "0" && !zero && actual > expected {
                return explain::no_bar_zero(stream, expected);
            }
        } else {
            let Some(_) = meter.written else {
                return explain::no_time(meter.name, timed_by);
            };
            if !meter.possible {
                return Some(explain::BAD_TIME.to_string());
            }
            if label == "0" && actual < expected && !actual.is_zero() {
                return Some(explain::no_partial(actual));
            }
            let parts: Vec<&[Item]> = items
                .split(|i| matches!(i, Item::Barcheck(_)))
                .filter(|p| p.iter().any(timed))
                .collect();
            let whole = |p: &&[Item]| total(p, false) == Some(expected);
            if parts.len() > 1 && parts.iter().all(whole) {
                return Some(explain::several_bars(parts.len()));
            }
        }
        let mut ratios = Vec::new();
        for it in items {
            crate::transforms::tree::walk(it, &mut |x| {
                if let Item::Tuplet(t) = x {
                    ratios.push(t.ratio.map(NonZeroU32::get));
                }
            });
        }
        let slow = ratios.iter().find(|r| r[0] < r[1]).copied();
        let counted = explain::Counted {
            voices: voice_lengths(items),
            tuplet: !ratios.is_empty(),
            turned: slow.filter(|_| actual > expected && total(items, true) == Some(expected)),
        };
        let source = match &meter.written {
            Some(time) if !pickup => explain::Source::Time(time),
            _ => explain::Source::Partial,
        };
        explain::length(actual, expected, source, &counted)
    }

    /// The items of a bar: placement, polyphony and the tier of every construct.
    fn bar_items(&mut self, items: &[Item], w: &mut BarWalk<'_>, depth: usize) {
        for it in items {
            self.bar_item(it, w, depth);
            if depth == 0 && timed(it) {
                w.started = true;
            }
        }
    }

    fn bar_item(&mut self, it: &Item, w: &mut BarWalk<'_>, depth: usize) {
        let at = w.at;
        match it {
            Item::Note(n) => {
                self.duration(&n.dur, Dur::Sounding, at);
                self.head(n.pitch.as_ref(), n.drum.as_deref(), w);
                self.pedal_music(w);
                self.posts(n.post.as_deref(), PostsOn::Sounding, at);
                w.event(true);
            }
            Item::Rest(r) => {
                self.duration(&r.dur, Dur::Sounding, at);
                self.pedal_music(w);
                self.posts(r.post.as_deref(), PostsOn::Rest, at);
                w.event(true);
            }
            Item::Mrest(r) => {
                self.duration(&r.dur, Dur::Silent, at);
                self.pedal_music(w);
                self.away(w, "change:rest");
                self.posts(r.post.as_deref(), PostsOn::FullRest, at);
                w.event(false);
            }
            Item::Skip(r) => {
                self.duration(&r.dur, Dur::Silent, at);
                self.posts(r.post.as_deref(), PostsOn::Spacer, at);
                w.event(false);
            }
            Item::Chord(c) => {
                self.duration(&c.dur, Dur::Sounding, at);
                self.pedal_music(w);
                for n in &c.notes {
                    self.head(n.pitch.as_ref(), n.drum.as_deref(), w);
                    self.posts(n.post.as_deref(), PostsOn::ChordMember, at);
                }
                self.posts(c.post.as_deref(), PostsOn::Sounding, at);
                w.event(true);
            }
            Item::Tuplet(t) => {
                if t.span.is_some() {
                    self.error_what("L1.syntax", "tuplet:span", at);
                }
                self.bar_items(&t.items, w, depth + 1);
                // Post-events after the group go to its last event (`front.rs bar_item`).
                match last_event_on(&t.items) {
                    Some(on) => self.posts(t.post.as_deref(), on, at),
                    None if t.post.as_ref().is_some_and(|p| !p.is_empty()) => {
                        self.error("music.unattached", Some(at));
                    }
                    None => {}
                }
            }
            Item::Grace(g) => {
                if g.braced.is_some() {
                    self.error_what("L1.syntax", "grace:braces", at);
                }
                if w.grace {
                    self.error_what("music.unsupported", "grace:nested", at);
                }
                let outer = std::mem::replace(&mut w.grace, true);
                self.bar_items(&g.items, w, depth + 1);
                w.grace = outer;
            }
            Item::AfterGrace(a) => {
                self.error_what("music.unsupported", r"\afterGrace", at);
                self.bar_item(&a.main, w, depth + 1);
                self.bar_items(&a.items, w, depth + 1);
            }
            Item::Sim(g) => {
                if w.grace {
                    self.error_what("music.unsupported", "grace:nested", at);
                }
                let seps = g
                    .items
                    .iter()
                    .filter(|i| matches!(i, Item::VoiceSep(_)))
                    .count();
                // Two to four voices, and no `<< \\ >>` inside a voice (`front.rs polyphony`).
                if seps > 0 && w.poly {
                    self.error_what("poly.count", "poly:nested", at);
                } else if seps > 0 && !(1..=3).contains(&seps) {
                    self.error("poly.count", Some(at));
                }
                // `<< { } { } >>` without `\\`: voices in a bar are separated.
                let parts = g
                    .items
                    .iter()
                    .filter(|i| !matches!(i, Item::Comment(_)))
                    .count();
                if seps == 0 && parts > 0 {
                    self.error_what("L1.syntax", "poly:separator", at);
                }
                let (outer, outer_sub) = (w.poly, w.sub);
                // Each voice starts on the staff the group starts on, and so does the music
                // after the group.
                let away = w.away;
                if seps > 0 && !outer {
                    // Each voice of `<< \\ >>` counts as its own voice of the bar, from 1
                    // (`front.rs polyphony`), for what a breath mark follows; a `\tempo` after
                    // a note of its voice stands inside the bar.
                    w.poly = true;
                    w.sub = 1;
                    for it in &g.items {
                        if matches!(it, Item::VoiceSep(_)) {
                            w.sub = w.sub.saturating_add(1);
                            w.voice_timed = false;
                            w.away = away;
                        } else if let Item::Seq(voice) = it {
                            for x in &voice.items {
                                self.bar_item(x, w, depth + 2);
                                w.voice_timed |= timed(x);
                            }
                        } else {
                            self.bar_item(it, w, depth + 1);
                            w.voice_timed |= timed(it);
                        }
                    }
                    w.voice_timed = false;
                    w.away = away;
                } else {
                    w.poly |= seps > 0;
                    self.bar_items(&g.items, w, depth + 1);
                }
                w.poly = outer;
                w.sub = outer_sub;
            }
            Item::Seq(g) => self.bar_items(&g.items, w, depth + 1),
            Item::Clef(_) | Item::Tempo(_) => {
                let after_voice_note = w.voice_timed && matches!(it, Item::Tempo(_));
                if !w.started && !after_voice_note {
                    self.error_what("bar.placement", command_word(it), at);
                }
                if w.drum && matches!(it, Item::Clef(_)) && !percussion(it) {
                    self.error("meaning.notation", Some(at));
                }
                if matches!(it, Item::Clef(_)) {
                    self.away(w, "change:clef");
                }
                self.attr_tier(it, at);
            }
            Item::Key(_) | Item::Time(_) | Item::Partial(_) | Item::Barline(_) | Item::Mark(_) => {
                self.error_what("bar.placement", command_word(it), at);
            }
            Item::Repeat(r) => {
                if r.kind == "tremolo" {
                    self.tremolo(r, w);
                    let outer = std::mem::replace(&mut w.tremolo, true);
                    self.bar_item(&r.music, w, depth + 1);
                    w.tremolo = outer;
                } else {
                    self.error_what("bar.placement", r"\repeat", at);
                    if r.kind == "unfold" {
                        self.error("L1.syntax", Some(at));
                    }
                }
            }
            Item::Barcheck(_) => self.error_what("L1.syntax", "barcheck:bar", at),
            Item::Ottava(_) if w.drum => self.error("meaning.notation", Some(at)),
            Item::Ottava(o) => {
                self.away(w, "change:clef");
                self.ottava_level(o.value, at);
            }
            Item::Change(c) => self.staff_change(c, w),
            Item::Transposition(_) => self.error("L1.absolute", Some(at)),
            Item::Command(c) if matches!(c.name.as_str(), "breathe" | "caesura") => self.breath(w),
            // The beam walk checks settings with transparent ordinary braces.
            Item::Command(c) if matches!(c.name.as_str(), "autoBeamOff" | "autoBeamOn") => {}
            Item::Command(c) => self.command(&c.name, at),
            Item::Verbatim(v) if w.drum && v.kind == "ottava" => {
                self.error("meaning.notation", Some(at));
            }
            Item::Verbatim(v) => self.verbatim(v, at, true),
            Item::Context(_) | Item::Lyrics(_) | Item::Lyricsto(_) | Item::Addlyrics(_) => {
                self.error_what("L1.syntax", "bar:context", at);
            }
            Item::Mode(md) => {
                self.error_what("L1.syntax", "bar:mode", at);
                self.bar_item(&md.music, w, depth + 1);
            }
            Item::BarRef(_) => self.error("file.forbidden", Some(at)),
            Item::Ref(r) => {
                let detail = explain::reference(&r.name, &|n| self.vars.contains_key(n));
                let line = self.word_line(at, &format!("\\{}", r.name));
                self.tell("file.forbidden", Some(at), line, Some(detail));
            }
            Item::VoiceSep(_) | Item::Comment(_) => {}
        }
    }

    /// The two staves of the keyboard part that shows `s` on one of them, its own staff first,
    /// when its stream may change between them.
    fn staff_pair(&self, s: &Shown) -> Option<StaffPair> {
        let own = s.staff.filter(|_| !s.pedal)?;
        let part = self.keyboards.iter().find(|k| k.contains(&own))?;
        if part.len() != 2 || self.staff_names[part.clone()].iter().any(|(_, drum)| *drum) {
            return None;
        }
        let named = |k: usize| Some((k, self.staff_names[k].0.clone().filter(|n| !n.is_empty())?));
        let (own, other) = (named(own)?, named(part.start + part.end - 1 - own)?);
        (own.1 != other.1).then_some(StaffPair { own, other })
    }

    /// `\change Staff = "…"` in a bar.
    fn staff_change(&mut self, c: &m::Change, w: &mut BarWalk<'_>) {
        let at = Some(w.at);
        let Some(pair) = w.staves.filter(|_| c.context == "Staff") else {
            return self.error_what("staff.change", "change:staves", w.at);
        };
        if w.grace || w.tremolo {
            self.error_what("staff.change", "change:group", w.at);
        }
        if c.to == pair.own.1 {
            w.away = false;
        } else if c.to == pair.other.1 {
            w.away = true;
        } else {
            let detail = explain::staff_name(&c.to, &pair.own.1, &pair.other.1);
            self.tell("staff.change", at, None, Some(detail));
        }
    }

    /// An item the stream does not write while it is on the other staff.
    fn away(&mut self, w: &BarWalk<'_>, what: &str) {
        if w.away {
            self.error_what("staff.change", what, w.at);
        }
    }

    /// Manual beams stay in one bar and voice. Tuplets are transparent; each written grace
    /// group has a separate beam state while the main voice's open beam is suspended.
    fn beam_scope(&mut self, items: &[Item], at: &str, nested: bool) {
        let mut walk = BeamWalk::default();
        self.beam_items(items, &mut walk, at, nested);
        self.beam_end(&mut walk, at);
    }

    fn beam_end(&mut self, walk: &mut BeamWalk, at: &str) {
        if walk.open {
            self.error_what("music.beam", "beam:boundary", at);
        }
        walk.open = false;
        walk.last = None;
    }

    fn beam_items(&mut self, items: &[Item], walk: &mut BeamWalk, at: &str, nested: bool) {
        for item in items {
            match item {
                Item::Note(note) => self.beam_event(
                    matches!(note.dur.base, m::Base::Fraction(n) if n >= 8),
                    note.post.as_deref().unwrap_or(&[]).iter(),
                    walk,
                    at,
                ),
                Item::Chord(chord) => {
                    for head in &chord.notes {
                        if head.post.as_deref().unwrap_or(&[]).iter().any(|post| {
                            matches!(post, Post::Beam { .. })
                                || matches!(post, Post::Command { name, .. } if name == "noBeam")
                        }) {
                            self.error_what("music.beam", "beam:chord", at);
                        }
                    }
                    self.beam_event(
                        matches!(chord.dur.base, m::Base::Fraction(n) if n >= 8),
                        chord.post.as_deref().unwrap_or(&[]).iter(),
                        walk,
                        at,
                    );
                }
                Item::Rest(rest) => {
                    self.beam_event(false, rest.post.as_deref().unwrap_or(&[]).iter(), walk, at)
                }
                Item::Mrest(rest) | Item::Skip(rest) => {
                    self.beam_event(false, rest.post.as_deref().unwrap_or(&[]).iter(), walk, at)
                }
                Item::Tuplet(tuplet) => {
                    self.beam_items(&tuplet.items, walk, at, true);
                    for post in tuplet.post.as_deref().unwrap_or(&[]) {
                        self.beam_post(post, walk, at);
                    }
                }
                Item::Grace(grace) => self.beam_scope(&grace.items, at, true),
                Item::Sim(group) => {
                    self.beam_end(walk, at);
                    for branch in group.items.split(|item| matches!(item, Item::VoiceSep(_))) {
                        self.beam_scope(branch, at, true);
                    }
                }
                Item::Seq(group) => self.beam_items(&group.items, walk, at, nested),
                Item::Command(command)
                    if nested && matches!(command.name.as_str(), "autoBeamOff" | "autoBeamOn") =>
                {
                    self.error_what("bar.placement", "beam:setting", at);
                }
                Item::Repeat(repeat) => {
                    self.beam_end(walk, at);
                    let mut inner = BeamWalk {
                        tremolo: true,
                        ..BeamWalk::default()
                    };
                    self.beam_items(
                        std::slice::from_ref(repeat.music.as_ref()),
                        &mut inner,
                        at,
                        true,
                    );
                    self.beam_end(&mut inner, at);
                }
                _ => {}
            }
        }
    }

    fn beam_event<'b>(
        &mut self,
        beamable: bool,
        posts: impl Iterator<Item = &'b Post>,
        walk: &mut BeamWalk,
        at: &str,
    ) {
        let beamable = beamable && !walk.tremolo;
        if walk.open && !beamable {
            self.error_what("music.beam", "beam:note", at);
        }
        walk.last = Some(BeamEvent {
            beamable,
            instructions: 0,
            manual: walk.open,
        });
        for post in posts {
            self.beam_post(post, walk, at);
        }
    }

    fn beam_post(&mut self, post: &Post, walk: &mut BeamWalk, at: &str) {
        if !matches!(post, Post::Beam { .. })
            && !matches!(post, Post::Command { name, .. } if name == "noBeam")
        {
            return;
        }
        let Some(last) = &mut walk.last else {
            self.error_what("music.beam", "beam:note", at);
            return;
        };
        last.instructions += 1;
        if last.instructions > 1 {
            self.error_what("music.beam", "beam:event", at);
        }
        match post {
            Post::Beam { value } => {
                if !last.beamable {
                    self.error_what("music.beam", "beam:note", at);
                }
                if matches!(value, m::BeamSide::Open) == walk.open {
                    self.error_what("music.beam", "beam:pair", at);
                }
                walk.open = matches!(value, m::BeamSide::Open);
                last.manual = true;
            }
            Post::Command { .. } if last.manual || walk.open => {
                self.error_what("music.beam", "beam:nobeam", at);
            }
            _ => {}
        }
    }

    /// A note's or chord member's head against its staff (`drummode`): on a drum staff a drum
    /// name of the Ariolos engraver's table, on a pitched staff a pitch. A pitched bar on a drum
    /// staff and a drum bar on a pitched staff are refused for their staff (`drums:drum_staff`,
    /// `drums:pitched_staff`), a wrong name in a drum bar by that name.
    fn head(&mut self, pitch: Option<&m::Pitch>, drum: Option<&str>, w: &BarWalk<'_>) {
        match (pitch, drum) {
            (Some(_), _) if w.drum && !w.drummode => {
                self.error_what("drummode", "drums:drum_staff", w.at);
            }
            (Some(p), _) if w.drummode => self.error_what("drummode", &pitch_what(p), w.at),
            (Some(p), _) => self.pitch(p, w.at),
            (None, Some(_)) if !w.drum => {
                self.error_what("drummode", "drums:pitched_staff", w.at);
            }
            (None, Some(d)) if !ariolos_engrave::drum_names().contains(&d) => {
                self.error_what("drummode", d, w.at);
            }
            _ => {}
        }
    }

    /// The pedal stream holds only spacers (`front.rs voices`).
    fn pedal_music(&mut self, w: &BarWalk<'_>) {
        if w.pedal {
            self.error_what("music.unsupported", "pedal:note", w.at);
        }
    }

    /// `\repeat tremolo` as the front draws it (`front.rs tremolo`): outside grace notes, one
    /// or two notes or chords without `:n`, a count from 1 to 1024, the parts of one undotted
    /// unscaled value of an eighth or shorter, adding up to one note value.
    fn tremolo(&mut self, r: &m::Repeat, w: &BarWalk<'_>) {
        // A `\change Staff` inside has an error of its own.
        let apart = |i: &Item| {
            matches!(i, Item::Comment(_) | Item::Barcheck(_) | Item::Change(_))
        };
        let items: Vec<&Item> = match r.music.as_ref() {
            Item::Seq(g) => g.items.iter().filter(|i| !apart(i)).collect(),
            one => vec![one],
        };
        let parts: Option<Vec<&m::Duration>> = items
            .iter()
            .map(|i| match i {
                Item::Note(n) if n.tremolo.is_none() => Some(&n.dur),
                Item::Chord(c) if c.tremolo.is_none() => Some(&c.dur),
                _ => None,
            })
            .collect();
        let count = r.count.filter(|c| (1..=1024).contains(c));
        let drawn = match (parts, count) {
            (Some(parts), Some(count)) if !w.grace && (1..=2).contains(&parts.len()) => {
                let first = parts[0];
                let same = parts
                    .iter()
                    .all(|d| d.scale.is_none() && d.base == first.base && d.dots == first.dots);
                let short =
                    first.dots.is_none() && matches!(first.base, m::Base::Fraction(n) if n >= 8);
                same && short && one_value(first, count, parts.len())
            }
            _ => false,
        };
        if !drawn {
            self.error("repeat.tremolo", Some(w.at));
        }
    }

    fn duration(&mut self, d: &m::Duration, of: Dur, at: &str) {
        match d.base {
            m::Base::Fraction(_) | m::Base::Breve => {}
            m::Base::Longa => self.error_what("music.unsupported", r"\longa", at),
            m::Base::Maxima => self.error_what("music.unsupported", r"\maxima", at),
        }
        // A factor only on `R` and `s`.
        if let (Some(scale), Dur::Sounding) = (d.scale, of) {
            self.error_what("music.unsupported", &factor_what(scale), at);
        }
    }

    fn pitch(&mut self, p: &m::Pitch, at: &str) {
        if p.alter.halves() % 2 != 0 {
            self.error_what("music.unsupported", &pitch_what(p), at);
        }
    }

    /// `\breathe` or `\caesura` in a bar: it follows the note, chord or rest written last before
    /// it in its voice of the bar (`front.rs breath`), one sign on each. None at the start of
    /// the bar or of a `<< \\ >>` voice, after `<< >>`, a spacer, `R` or a grace note, inside
    /// grace notes, or a second one: `music.unattached` (`breath:place`).
    fn breath(&mut self, w: &mut BarWalk<'_>) {
        let sub = w.sub;
        let grace = w.grace;
        match w.last.as_mut() {
            Some(l) if !grace && l.sub == sub && l.plain && !l.breathed => l.breathed = true,
            _ => self.error_what("music.unattached", "breath:place", w.at),
        }
    }

    /// A command word that is no typed item: none is v1 (see [`BAR_COMMANDS`]), and
    /// `\breathe` or `\caesura` here stands outside a bar (`breath:place`).
    fn command(&mut self, name: &str, at: &str) {
        let word = format!("\\{name}");
        if matches!(name, "breathe" | "caesura") {
            self.error_what("bar.placement", "breath:place", at);
        } else if name == "fine" {
            // An assembly reads it as a bar mark ([`Checker::bar_marks`]): here it stands in a
            // bar.
            self.error_what("bar.placement", "mark:bar", at);
        } else if matches!(name, "textMark" | "textEndMark" | "jump") {
            // Without its text.
            self.error_what("mark.markup", "mark:text", at);
        } else if name == "segnoMark" {
            self.error_what("music.unsupported", "segno:third", at);
        } else if name == "codaMark" {
            self.error_what("music.unsupported", "coda:third", at);
        } else if matches!(name, "pageBreak" | "noBreak" | "noPageBreak") {
            self.error("file.forbidden", Some(at));
        } else if name == "section" {
            self.error_what("L1.syntax", r"\section", at);
        } else if name == "alternative" {
            // `\alternative` with no `\repeat` before it.
            self.error("repeat.alternative", Some(at));
        } else if LAYOUT_COMMANDS.contains(&name) {
            self.error_what("layout.lilypond", &word, at);
        } else {
            self.unsupported_word(&word, at);
        }
    }

    /// `music.unsupported` for a command word written on its own in a bar; `\finger` there
    /// stands before its note (`finger:place`).
    fn unsupported_word(&mut self, word: &str, at: &str) {
        let what = if word == r"\finger" {
            "finger:place"
        } else if matches!(word, r"\repeatTie" | r"\laissezVibrer") {
            "half-tie:place"
        } else {
            word
        };
        // `\mark A` of an assembly: a command the notation has, in another form.
        let form = explain::form(word).filter(|_| !at.contains('.'));
        let line = form.and_then(|_| self.word_line(at, word));
        let detail = form.map(str::to_string);
        self.tell_what("music.unsupported", Some(what), Some(at), line, detail);
    }

    fn verbatim(&mut self, v: &m::Verbatim, at: &str, in_bar: bool) {
        let kind = v.kind.as_str();
        match kind {
            "section_label" | "time" | "time_grouping" if in_bar => {
                self.error("bar.placement", Some(at));
            }
            "section_label" | "time" | "time_grouping" => {}
            "mark" => self.error_what("L1.syntax", "mark:form", at),
            // `\transpose` and friends are the parser's own `L1.absolute` finding.
            "pitch_function" => {}
            "transposition" => self.error("L1.absolute", Some(at)),
            // A bar mark inside a bar; an assembly reads them itself ([`Checker::bar_marks`]).
            "text_mark" | "jump" | "segno" | "coda" if in_bar => {
                self.error_what("bar.placement", "mark:bar", at);
            }
            // Elsewhere than in a bar or an assembly ([`Checker::assembly`] reads those).
            "text_mark" | "jump" | "segno" | "coda" => {
                if let Err((code, what)) = bar_mark_of(v) {
                    self.push_what(false, code, what.as_deref(), Some(at), None);
                }
            }
            "ottava" => self.error("ottava.level", Some(at)),
            // An instrument change inside the music: a part names its instrument once, in
            // `\with` (the importer moves the initial settings there).
            "set:instrumentName" | "set:shortInstrumentName" | "set:midiInstrument" => {
                self.error_what("set.midpiece", &kind["set:".len()..], at);
            }
            "instrument" => self.error_what("set.midpiece", r"\instrumentSwitch", at),
            "bend" => self.error_what("music.unsupported", r"\bendAfter", at),
            "command:volta" => self.error_what("repeat.volta", r"\volta", at),
            k if k.starts_with("command:") => {
                let word = format!("\\{}", &k["command:".len()..]);
                self.unsupported_word(&word, at);
            }
            k if k.starts_with("set") && v.lily.contains("stanza") => {
                self.error_what("music.unsupported", "stanza:music", at);
            }
            // `\key C \major`: the parser leaves the `\key` and its mode apart.
            _ if v.lily.starts_with(r"\key")
                || v.lily
                    .strip_prefix('\\')
                    .is_some_and(|w| V1_MODES.contains(&w)) =>
            {
                let (line, detail) = if in_bar && self.word_line(at, r"\drummode").is_some() {
                    (None, Some(explain::DRUM_KEY.to_string()))
                } else {
                    self.key_without_mode(at).unzip()
                };
                self.tell_what("L2.verbatim", Some("key:tonic"), Some(at), line, detail);
            }
            _ => self.setting(&v.lily, at),
        }
    }

    /// `L2.verbatim` for the setting `lily`, with its command as `what` (`\override` of
    /// `\once \override NoteHead.color = #red`).
    fn setting(&mut self, lily: &str, at: &str) {
        let words = || lily.split_whitespace().filter(|w| w.starts_with('\\'));
        let command = words().find(|w| !matches!(*w, r"\once" | r"\temporary"));
        let command = command.or_else(|| words().next());
        let span = self.span(at);
        let unseen = self.toks[span.clone()]
            .iter()
            .find(|t| explain::unseen_in(t))
            .map(|t| self.lines.line(t.start));
        let (line, detail) = if let Some(line) = unseen {
            (Some(line), Some(explain::UNSEEN.to_string()))
        } else if let Some(word) = command {
            let form = explain::form(word).map(str::to_string);
            (form.as_ref().and_then(|_| self.word_line(at, word)), form)
        } else if V1_MODES.contains(&lily.trim()) {
            let mode = lily.trim();
            let text = format!(
                r"The mode of a \key needs a backslash. Write \{mode} after the note: \key c \{mode} for example."
            );
            (None, Some(text))
        } else {
            let toks = &self.toks[span];
            let drums = toks.iter().take(6).any(|t| t.text == r"\drummode");
            (None, drums.then(|| explain::drum_bar(toks)).flatten())
        };
        self.tell_what("L2.verbatim", command, Some(at), line, detail);
    }

    fn posts(&mut self, posts: Option<&[Post]>, on: PostsOn, at: &str) {
        let silent = matches!(on, PostsOn::Spacer | PostsOn::FullRest);
        let sounding = matches!(on, PostsOn::Sounding | PostsOn::ChordMember);
        for p in posts.unwrap_or(&[]) {
            match p {
                // A tie joins notes: none on a rest, a spacer or `R`.
                Post::Tie { .. } if !sounding => self.error("music.tie", Some(at)),
                // A tie's side belongs to the head or to the whole chord. The parser reads
                // the neutral '-' spelling as no forced direction.
                Post::Tie { .. } => {}
                // A slur takes its side at the opening, never at the closing mark.
                Post::Slur {
                    value: m::SlurSide::Close,
                    dir: Some(_),
                } => {
                    self.error_what("music.side", ")", at);
                }
                Post::PhrasingSlur {
                    value: m::SlurSide::Close,
                    dir: Some(_),
                } => {
                    self.error_what("music.side", r"\)", at);
                }
                Post::Slur { .. } | Post::PhrasingSlur { .. } => {}
                // Bracket pairing and event kinds are checked together by the bar's beam walk.
                Post::Beam { .. } => {}
                Post::StringNumber { value } => {
                    self.error_what("music.unsupported", &format!("\\{value}"), at);
                }
                // Dynamics and hairpins stand on the staff's one dynamics line (`music.side`).
                Post::Dynamic { value, dir } => {
                    if dir.is_some() {
                        self.error_what("music.side", &format!("\\{value}"), at);
                    } else {
                        self.listed(V1_DYNAMICS, value, at);
                    }
                }
                Post::Hairpin { value, dir } => match (value.as_str(), dir) {
                    ("cr" | "decr" | "endcr" | "enddecr", _) => {
                        self.error_what("L1.syntax", &format!("\\{value}"), at);
                    }
                    // LilyPond ends a hairpin at these as at `\!`; they are no dynamic the
                    // notation draws.
                    ("endcresc" | "enddim" | "enddecresc", None) => {
                        self.error_what("music.unsupported", &format!("\\{value}"), at);
                    }
                    (v, Some(_)) => self.error_what("music.side", &format!("\\{v}"), at),
                    // `\<`, `\>`, `\!`, and `\cresc`, `\decresc`, `\dim` as spelled-out hairpins.
                    (_, None) => {}
                },
                Post::Articulation { .. } if on == PostsOn::Spacer => {
                    self.error("music.unattached", Some(at));
                }
                Post::Articulation { name, .. } => self.listed(V1_ARTICULATIONS, name, at),
                // A post command is one of the list or a script (the parser hands some scripts
                // over as commands); anything else is refused.
                Post::Command { name, dir } => {
                    let drawn = V1_POST_COMMANDS.contains(&name.as_str());
                    let half_tie = matches!(name.as_str(), "repeatTie" | "laissezVibrer");
                    let sideless = drawn && !half_tie && name != "startTrillSpan";
                    if on != PostsOn::Sounding
                        && matches!(
                            name.as_str(),
                            "glissando" | "startTrillSpan" | "stopTrillSpan"
                        )
                    {
                        self.error_what("music.spanner", &format!("\\{name}"), at);
                    } else if half_tie && !sounding {
                        self.error_what("music.unattached", "half-tie:rest", at);
                    } else if dir.is_some() && sideless {
                        self.error_what("music.side", &format!("\\{name}"), at);
                    } else if name == "arpeggio" && !sounding {
                        // An arpeggio stands beside the heads of its chord (`columns.rs
                        // place_arpeggio`); on a rest it would vanish.
                        self.error_what("music.unattached", "arpeggio:rest", at);
                    } else if drawn {
                        // A mark of its own (`\arpeggio`, `\sustainOn`, `\cresc` …).
                    } else if on == PostsOn::Spacer && V1_ARTICULATIONS.contains(&name.as_str()) {
                        self.error("music.unattached", Some(at));
                    } else {
                        self.listed(V1_ARTICULATIONS, name, at);
                    }
                }
                // Fingerings on notes, chords and rests; digits drawn from 0 to 9.
                Post::Fingering { .. } if silent => self.error("music.unattached", Some(at)),
                Post::Fingering { value, .. } => match value {
                    m::FingeringValue::Number(0..=9) => {}
                    m::FingeringValue::Number(n) => {
                        self.error_what("music.unsupported", &format!("-{n}"), at);
                    }
                    m::FingeringValue::Text(_) => {
                        self.error_what("music.unsupported", "finger:form", at);
                    }
                },
                // Without a side (`-"x"`) a text stands above.
                Post::Text { text, .. } => {
                    if spelled_hairpin_text(text) {
                        self.error_what("L1.syntax", "text:cresc", at);
                    }
                }
                Post::Markup { lily, .. } => match markup_tier(lily) {
                    Tier::Forbidden(what) => self.error_what("L1.syntax", what, at),
                    Tier::V1 => {}
                },
                // `\finger` with one to five digits on a note, chord or rest (`\finger "4-5"`,
                // also `-\finger`, `\finger 3`, `"1-2-3"`, `"2 - 3"`); one the front cannot draw
                // (`\finger \markup`, `\rightHandFinger`) is refused by its word.
                Post::Verbatim { lily } if is_finger_function(lily) => {
                    if silent {
                        self.error("music.unattached", Some(at));
                        continue;
                    }
                    if finger_post(lily).is_none() {
                        let word = first_command(lily);
                        let what = if word == r"\finger" {
                            "finger:form"
                        } else {
                            word
                        };
                        self.error_what("music.unsupported", what, at);
                    }
                }
                Post::Verbatim { lily } => self.setting(lily, at),
            }
        }
    }

    /// Reuse the gate's parse, including the optional export parse for polyphonic
    /// drum bars. Validation needs written events, not SVG selection offsets.
    fn check_front(&mut self) {
        use ariolos_engrave::ir::Mark as Written;
        let export = self.export.as_ref().and_then(Option::as_ref);
        let (piece, warnings) =
            match ariolos_engrave::front::from_parsed_with_export(self.parsed, export) {
                Ok(built) => built,
                // The engraver's own refusal of what the rules above already checked.
                Err(e) if e.code == "front.staff_change" => return,
                Err(e) => {
                    // The front pairs glissandi, including adjacency across bar lines.
                    if e.code == "music.spanner" {
                        self.push_what(false, e.code, Some(r"\glissando"), e.at.as_deref(), None);
                    } else {
                        let (line, detail) = self.front_cause(e.code, e.at.as_deref());
                        self.tell("self_check.strict", e.at.as_deref(), line, detail);
                    }
                    return;
                }
            };
        for w in warnings {
            if w.code == "front.lyrics_count" {
                self.warn("lyrics.count", w.at.as_deref());
            } else {
                let (line, detail) = self.front_cause(w.code, w.at.as_deref());
                self.tell("self_check.strict", w.at.as_deref(), line, detail);
            }
        }

        // Check before MusicXML repairs malformed spans. The engraver already
        // resolved tuplets, grace order and voice branches. A stop on the same
        // note as a start must close the incoming trill first. Open ends are legal.
        if !self.text.contains("TrillSpan") {
            return;
        }
        let mut open = HashSet::new();
        for voice in piece.measures.iter().flat_map(|m| &m.voices) {
            for event in &voice.events {
                let key = (voice.voice, event.sub);
                let place = || format!("{}.{}", event.src.stream, event.src.label);
                for mark in &event.marks {
                    if *mark == Written::TrillEnd && !open.remove(&key) {
                        self.error_what("music.spanner", r"\stopTrillSpan", &place());
                    }
                }
                for mark in &event.marks {
                    if matches!(mark, Written::TrillStart { .. }) && !open.insert(key) {
                        self.error_what("music.spanner", r"\startTrillSpan", &place());
                    }
                }
            }
        }
    }

    /// Line and message for the error `code` of the front in a text the checks accept, where
    /// the tokens show its cause.
    fn front_cause(&self, code: &str, at: Option<&str>) -> (Option<u32>, Option<String>) {
        if let Some(verse) = &self.no_verse {
            let lyrics = || {
                let of = self.vars.iter();
                of.filter(|(_, (kind, _))| *kind == VarKind::Lyrics)
                    .map(|(name, _)| *name)
            };
            let close = explain::close_names(verse, lyrics());
            let mut lyrics = lyrics();
            let only = lyrics.next().filter(|_| lyrics.next().is_none());
            let close = match only {
                Some(one) if close.is_empty() => format!(r"\{one}"),
                _ => close,
            };
            return (self.reference_line(verse), explain::no_verse(verse, &close));
        }
        if code == "front.score_music" {
            return (None, Some(explain::GROUP_BRACES.to_string()));
        }
        let header = self.toks.iter().position(|t| t.text == r"\header");
        if let Some(from) = header {
            let end = self.toks[from..]
                .iter()
                .position(|t| t.kind == Kind::BraceClose);
            let header = &self.toks[from..from + end.unwrap_or(0)];
            if let Some(k) = explain::broken_title(header) {
                let line = self.lines.line(header[k].start);
                return (Some(line), Some(explain::TITLE_QUOTES.to_string()));
            }
        }
        let bar = at.and_then(|a| a.split(':').next()).unwrap_or("");
        (None, explain::unreadable(&self.toks[self.span(bar)]))
    }

    // ---- ties and slurs, on the interpretation ------------------------------------------------------

    /// `music.tie` (a tie that reaches no equal pitch; `tie:grace` for one on a grace note,
    /// which strict notation does not tie, not even to its main note, and for one LilyPond
    /// ends on a grace note of its pitch; `tie:spelling` for one into another spelling of its
    /// sound) and `music.spanner` (a slur LilyPond does not engrave as written), read from our
    /// interpretation of the text.
    fn timeline(&mut self) {
        let Ok(it) = ariolos_musicxml::interpret_source(self.text) else {
            return;
        };
        // Code, `what`, staff, voice, moment.
        type Found<'v> = (
            &'static str,
            Option<&'static str>,
            usize,
            Option<&'v str>,
            Q,
        );
        let mut found: Vec<Found> = Vec::new();
        for v in it.timeline.voices.iter().filter(|v| !v.null) {
            let voice = v.name.as_deref();
            // Slurs open and close in order within one voice (LilyPond pairs them there).
            let mut open: Vec<(u32, usize, Q)> = Vec::new();
            let mut trill: Option<usize> = None;
            for (k, ev) in v.events.iter().enumerate() {
                let mut unopened = false;
                for mk in &ev.marks {
                    match mk {
                        Mark::Slur(Side::Start, n) => open.push((*n, ev.staff, ev.onset)),
                        Mark::Slur(Side::Stop, n) => match open.iter().rposition(|o| o.0 == *n) {
                            Some(k) => {
                                open.remove(k);
                            }
                            None => {
                                unopened = true;
                                let what = Some("slur:close");
                                found.push(("music.spanner", what, ev.staff, voice, ev.onset));
                            }
                        },
                        _ => {}
                    }
                }
                // LilyPond ignores a `)` that nothing opened, too: one error for it.
                if !ev.slur_fixes.is_empty() && !unopened {
                    let what = Some("slur:order");
                    found.push(("music.spanner", what, ev.staff, voice, ev.onset));
                }
                for mk in &ev.marks {
                    match mk {
                        Mark::TrillSpan(Side::Start) => trill = Some(ev.staff),
                        Mark::TrillSpan(Side::Stop) => {
                            if trill.take().is_some_and(|staff| staff != ev.staff) {
                                let what = Some("trill:staff");
                                found.push(("music.spanner", what, ev.staff, voice, ev.onset));
                            }
                        }
                        _ => {}
                    }
                }
                if let EvKind::Note(heads) = &ev.kind {
                    // LilyPond prints a tie between two staves away from both notes.
                    let next = v.events[k + 1..].iter().find(|n| n.grace.is_none());
                    let tied = heads.iter().any(|h| h.tie_start);
                    if tied && next.is_some_and(|n| n.staff != ev.staff) {
                        let what = Some("tie:staff");
                        found.push(("music.tie", what, ev.staff, voice, ev.onset));
                    }
                    if heads
                        .iter()
                        .any(|h| (ev.tie_post || h.tie_post) && !h.tie_start)
                    {
                        let what = ev.grace.is_some().then_some("tie:grace");
                        found.push(("music.tie", what, ev.staff, voice, ev.onset));
                    }
                    // LilyPond ties into the next note of the voice of the tied pitch, a grace
                    // note too (it passes over grace notes of other pitches): where one of the
                    // grace notes that follow holds the pitch, it ends the tie there, while our
                    // reading (and the Ariolos engraver) carries the tie over them to the main
                    // note.
                    let graces = v.events[k + 1..]
                        .iter()
                        .take_while(|next| next.grace.is_some() && ev.grace.is_none());
                    let into_grace = graces
                        .filter_map(|next| match &next.kind {
                            EvKind::Note(grace) => Some(grace),
                            _ => None,
                        })
                        .any(|grace| {
                            heads
                                .iter()
                                .filter(|h| (ev.tie_post || h.tie_post) && h.tie_start)
                                .any(|h| grace.iter().any(|g| g.pitch == h.pitch))
                        });
                    if into_grace {
                        found.push(("music.tie", Some("tie:grace"), ev.staff, voice, ev.onset));
                    }
                    // A tie into a note of the same sound spelled otherwise (`fs''2~ gf''2`):
                    // LilyPond ties the two, the Ariolos engraver ties only equal spellings.
                    let next = v.events[k + 1..].iter().find(|n| n.grace.is_none());
                    if let Some(EvKind::Note(next)) = next.map(|n| &n.kind) {
                        let respelled = ev.grace.is_none()
                            && heads
                                .iter()
                                .filter(|h| (ev.tie_post || h.tie_post) && h.tie_start)
                                .any(|h| !next.iter().any(|x| x.pitch == h.pitch));
                        if respelled {
                            let what = Some("tie:spelling");
                            found.push(("music.tie", what, ev.staff, voice, ev.onset));
                        }
                    }
                }
            }
            found.extend(
                open.into_iter()
                    .map(|(_, staff, t)| ("music.spanner", Some("slur:open"), staff, voice, t)),
            );
        }
        // `\sustainOff` with no pedal down on its staff (LilyPond: "cannot find start of piano
        // pedal"); the pedal is the staff's, whichever voice writes it.
        // Per staff: each sustain mark's moment, whether it presses, and its voice.
        type Sustain<'v> = (Q, bool, Option<&'v str>);
        let mut pedals: BTreeMap<usize, Vec<Sustain<'_>>> = BTreeMap::new();
        for v in it.timeline.voices.iter().filter(|v| !v.null) {
            for ev in &v.events {
                for d in &ev.dirs {
                    let DirKind::Pedal(p) = &d.kind else { continue };
                    if p.pedal != Pedal::Sustain {
                        continue;
                    }
                    let down = !matches!(p.action, PedalAction::Up);
                    pedals
                        .entry(ev.staff)
                        .or_default()
                        .push((ev.onset, down, v.name.as_deref()));
                }
            }
        }
        for (staff, mut marks) in pedals {
            // At one moment a release before a press: `\sustainOff\sustainOn` changes.
            marks.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut down = false;
            for (t, press, voice) in marks {
                if !press && !down {
                    found.push(("music.spanner", Some("pedal:close"), staff, voice, t));
                }
                down = press;
            }
        }
        for (code, what, staff, voice, t) in found {
            let (at, line) = crate::meaning::locate(self.text, &it, staff, voice, t);
            // The bar, without the beat: strict issues are placed by bar.
            let at = at.map(|a| a.split(':').next().unwrap_or(&a).to_string());
            let before = self.errors.len();
            self.push_what(false, code, what, at.as_deref(), line);
            let Some(place) = at.as_deref().filter(|_| self.errors.len() > before) else {
                continue;
            };
            // A bar of the stream that cannot be read, or is too long or short, hides the
            // other end of a slur or moves the place.
            let stream = place.split('.').next().unwrap_or(place);
            let of = |i: &&Issue| {
                matches!(i.code.as_str(), "L3.text_only" | "L1.bar_length")
                    && i.at
                        .as_deref()
                        .is_some_and(|a| a.split('.').next() == Some(stream))
            };
            let cause = self.errors[..before].iter().find(of);
            let detail = cause
                .and_then(|i| i.at.as_deref())
                .and_then(explain::pairs_unsure);
            if let (Some(detail), Some(issue)) = (detail, self.errors.last_mut()) {
                issue.detail = Some(detail);
            }
        }
    }
}

// ---- helpers -----------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parent {
    Top,
    Group,
    Keyboard,
    Staff {
        drum: bool,
        timpani: bool,
        staff: usize,
    },
    Voice {
        drum: bool,
        timpani: bool,
        pedal: bool,
        staff: usize,
    },
}

/// A `\with` block as a part reads it.
#[derive(Debug, Default)]
struct With {
    name: bool,
    short: bool,
    midi: Option<String>,
    /// Something other than the three properties as plain strings.
    bad: bool,
}

impl With {
    fn read(items: Option<&[BlockItem]>) -> With {
        let mut w = With::default();
        for it in items.unwrap_or(&[]) {
            match it {
                BlockItem::Comment(_) => {}
                BlockItem::Assign(a)
                    if WITH_PROPERTIES.contains(&a.name.as_str()) && plain_string(&a.value) =>
                {
                    match a.name.as_str() {
                        "instrumentName" => w.name = true,
                        "shortInstrumentName" => w.short = true,
                        _ => w.midi = Some(unquoted(&a.value)),
                    }
                }
                _ => w.bad = true,
            }
        }
        w
    }
}

/// What a post-event list stands on, which sets what may stand there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PostsOn {
    /// A complete note or chord.
    Sounding,
    ChordMember,
    Rest,
    /// A spacer: no articulation, fingering or tie.
    Spacer,
    /// A whole-bar rest `R`: no fingering or tie.
    FullRest,
}

/// What a duration stands on: a factor `*n/d` is v1 only on a spacer and on `R`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dur {
    Sounding,
    Silent,
}

/// Beam instructions in one written voice, with separate state for grace groups.
#[derive(Default)]
struct BeamWalk {
    open: bool,
    last: Option<BeamEvent>,
    tremolo: bool,
}

struct BeamEvent {
    beamable: bool,
    instructions: usize,
    manual: bool,
}

/// A bar being walked: its place, whether a timed event came before, whether its stream is
/// shown on a drum staff or is the pedal stream, and whether the walk is in grace notes or in
/// a voice of `<< \\ >>`.
struct BarWalk<'p> {
    at: &'p str,
    started: bool,
    /// Shown on a drum staff.
    drum: bool,
    /// A `\drummode` bar.
    drummode: bool,
    pedal: bool,
    grace: bool,
    /// Inside a voice of `<< \\ >>`.
    poly: bool,
    /// The voice of the bar being walked: 0, or the voice of `<< \\ >>` from 1.
    sub: u8,
    /// The last note, chord, rest, spacer or `R` walked in the bar, as [`Checker::breath`]
    /// needs it.
    last: Option<LastEvent>,
    /// Inside a voice of `<< \\ >>`: a note, rest or spacer of that voice came before.
    voice_timed: bool,
    /// The staves of the stream when it may change between them, and whether it is on the
    /// other one.
    staves: Option<&'p StaffPair>,
    away: bool,
    /// Inside a `\repeat tremolo`.
    tremolo: bool,
}

/// The two staves of a keyboard part, for a stream shown on one of them: staff number and name.
struct StaffPair {
    own: (usize, String),
    other: (usize, String),
}

impl StaffPair {
    /// Whether the bar `items` goes to the other staff.
    fn leaves(&self, items: &[Item]) -> bool {
        let mut found = false;
        for it in items {
            crate::transforms::tree::walk(it, &mut |x| {
                found |= matches!(x, Item::Change(c) if c.to == self.other.1);
            });
        }
        found
    }
}

/// The event a `\breathe` or `\caesura` would follow (`front.rs breath`).
#[derive(Clone, Copy)]
struct LastEvent {
    sub: u8,
    /// A note, chord or rest outside grace notes.
    plain: bool,
    /// A breath mark or caesura follows it already.
    breathed: bool,
}

impl<'p> BarWalk<'p> {
    fn new(at: &'p str, drum: bool, drummode: bool, pedal: bool) -> BarWalk<'p> {
        BarWalk {
            at,
            started: false,
            drum,
            drummode,
            pedal,
            grace: false,
            poly: false,
            sub: 0,
            last: None,
            voice_timed: false,
            staves: None,
            away: false,
            tremolo: false,
        }
    }

    /// A note, chord or rest (`sounding`), or a spacer or `R`, was walked.
    fn event(&mut self, sounding: bool) {
        self.last = Some(LastEvent {
            sub: self.sub,
            plain: sounding && !self.grace,
            breathed: false,
        });
    }
}

const RANK_VOICE: u8 = 0;
const RANK_CLEF: u8 = 1;
const RANK_KEY: u8 = 2;
const RANK_TIME: u8 = 3;
const RANK_TEMPO: u8 = 4;
const RANK_MARK: u8 = 5;
const RANK_PARTIAL: u8 = 6;
const RANK_BAR: u8 = 7;

/// What every assembly of the score must share, from [`Checker::assembly`].
#[derive(Debug, Clone)]
struct Skeleton {
    /// Repeats and endings, by reference count.
    repeats: String,
    /// `\time` and `\bar` changes.
    changes: String,
    /// Where `\key` changes; `None` for an assembly that writes no keys.
    keys: Option<String>,
    /// The bar marks, by the number of references before each and whether each ends the bar
    /// before (else it starts the bar after), as written.
    marks: Vec<(usize, bool, String)>,
}

/// A bar mark of an assembly as the front reads it (`front.rs BarMarkReq`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BarMarkKind {
    Text,
    TextEnd,
    Jump,
    Fine,
    /// `\segnoMark` with its number (`None`: `\default`).
    Segno(Option<u32>),
    Coda(Option<u32>),
}

impl BarMarkKind {
    /// It stands at the end of the bar before it, else at the start of the bar after it.
    fn at_end(self) -> bool {
        !matches!(self, BarMarkKind::Text | BarMarkKind::Segno(_))
    }

    /// One of its kind at a bar line (texts stack).
    fn once(self) -> bool {
        !matches!(self, BarMarkKind::Text | BarMarkKind::TextEnd)
    }

    fn word(self) -> &'static str {
        match self {
            BarMarkKind::Text => r"\textMark",
            BarMarkKind::TextEnd => r"\textEndMark",
            BarMarkKind::Jump => r"\jump",
            BarMarkKind::Fine => r"\fine",
            BarMarkKind::Segno(_) => r"\segnoMark",
            BarMarkKind::Coda(_) => r"\codaMark",
        }
    }
}

/// The parser's kinds of the bar marks it leaves as level-2 placeholders (`ariolos-score`
/// `parser/text.rs nav_kind`).
fn is_bar_mark(kind: &str) -> bool {
    matches!(kind, "text_mark" | "jump" | "segno" | "coda")
}

/// The bar mark of a placeholder of [`is_bar_mark`], or the refusal of its argument as (code,
/// what), as `front.rs bar_mark_req` reads it: a text (`\textMark`, `\textEndMark`,
/// `\jump`) is a plain string that holds a word or a styled text of [`markup_tier`], else
/// `mark.markup` (with the markup command that cannot hold, or `mark:text`); a sign takes
/// `\default`, 1 or 2, else `music.unsupported`.
fn bar_mark_of(v: &m::Verbatim) -> Result<BarMarkKind, (&'static str, Option<String>)> {
    let mut words = v.lily.split_whitespace();
    let word = words.next().unwrap_or("");
    match v.kind.as_str() {
        "segno" | "coda" => {
            let n = match words.collect::<Vec<_>>().as_slice() {
                [r"\default"] => Some(None),
                [n] => n
                    .parse::<u32>()
                    .ok()
                    .filter(|n| (1..=2).contains(n))
                    .map(Some),
                _ => None,
            };
            let segno = v.kind == "segno";
            match n {
                Some(n) if segno => Ok(BarMarkKind::Segno(n)),
                Some(n) => Ok(BarMarkKind::Coda(n)),
                None => Err((
                    "music.unsupported",
                    Some(if segno { "segno:third" } else { "coda:third" }.to_string()),
                )),
            }
        }
        _ => {
            let body = v.lily.trim().strip_prefix(word).unwrap_or("").trim();
            let ok = if body.starts_with('"') {
                unquote_plain(body).is_some_and(|t| !t.trim().is_empty())
            } else if body.starts_with(r"\markup") {
                match markup_tier(body) {
                    Tier::V1 => true,
                    Tier::Forbidden(w) if w.starts_with('\\') => {
                        return Err(("mark.markup", Some(w.to_string())))
                    }
                    Tier::Forbidden(_) => false,
                }
            } else {
                false
            };
            if !ok {
                return Err(("mark.markup", Some("mark:text".to_string())));
            }
            Ok(match (v.kind.as_str(), word) {
                ("jump", _) => BarMarkKind::Jump,
                (_, r"\textEndMark") => BarMarkKind::TextEnd,
                _ => BarMarkKind::Text,
            })
        }
    }
}

/// An assembly item, flattened (repeats become open, alternative and close markers).
#[derive(Debug, Clone)]
enum Asm<'a> {
    Ref(&'a str, &'a str),
    Check,
    Comment,
    /// A change: its head rank (`RANK_*`) and the item.
    Attr(u8, &'a Item),
    /// Position-sensitive staff change; does not reorder the assembly head.
    Ottava(&'a m::Ottava),
    Open(String, Option<i64>),
    Alt,
    Close,
    /// Anything else: layout commands and placeholders are judged as such, the rest is
    /// `asm.shape`.
    Other(&'a Item),
}

fn flatten<'a>(items: &'a [Item], out: &mut Vec<Asm<'a>>) {
    for it in items {
        match it {
            Item::BarRef(r) => out.push(Asm::Ref(&r.stream, &r.label)),
            Item::Barcheck(_) => out.push(Asm::Check),
            Item::Comment(_) => out.push(Asm::Comment),
            Item::Seq(g) => flatten(&g.items, out),
            Item::Repeat(r) => {
                out.push(Asm::Open(r.kind.clone(), r.count));
                flatten(std::slice::from_ref(&*r.music), out);
                for alt in r.alternatives.iter().flatten() {
                    out.push(Asm::Alt);
                    flatten(std::slice::from_ref(alt), out);
                }
                out.push(Asm::Close);
            }
            Item::Command(c) if voice_role(&c.name) => out.push(Asm::Attr(RANK_VOICE, it)),
            Item::Clef(_) => out.push(Asm::Attr(RANK_CLEF, it)),
            Item::Ottava(o) => out.push(Asm::Ottava(o)),
            Item::Key(_) => out.push(Asm::Attr(RANK_KEY, it)),
            Item::Time(_) => out.push(Asm::Attr(RANK_TIME, it)),
            Item::Verbatim(v) if v.kind == "time" || v.kind == "time_grouping" => {
                out.push(Asm::Attr(RANK_TIME, it));
            }
            Item::Tempo(_) => out.push(Asm::Attr(RANK_TEMPO, it)),
            Item::Mark(_) => out.push(Asm::Attr(RANK_MARK, it)),
            Item::Verbatim(v) if v.kind == "section_label" => out.push(Asm::Attr(RANK_MARK, it)),
            Item::Partial(_) => out.push(Asm::Attr(RANK_PARTIAL, it)),
            Item::Verbatim(v) if v.kind == "mark" => out.push(Asm::Attr(RANK_MARK, it)),
            Item::Barline(_) => out.push(Asm::Attr(RANK_BAR, it)),
            _ => out.push(Asm::Other(it)),
        }
    }
}

/// The text of a `\time`, `\partial` or `\bar` change, for comparing assemblies.
fn attr_text(it: &Item) -> String {
    match it {
        Item::Time(t) => format!("t{}", t.value),
        Item::Partial(p) => format!("p{}", ariolos_score::vocab::dur_text(&p.dur)),
        Item::Verbatim(v) => format!(
            "t{}",
            v.lily.split_whitespace().collect::<Vec<_>>().join(" ")
        ),
        Item::Barline(b) => format!("b{}", b.value),
        _ => String::new(),
    }
}

/// A clef or key at a place, from [`Checker::clef_marks`] and [`key_marks`]: (bar label, onset,
/// what it sets).
type ClefMark = (String, Frac, std::cmp::Reverse<Frac>, String);

/// A stream of a staff with the clefs and the keys it gives.
type StaffMarks<'s> = (&'s str, Vec<ClefMark>, Vec<ClefMark>, Vec<ClefMark>);

/// The keys an assembly gives its staff, at the bar reference they stand before.
fn key_marks(items: &[Asm<'_>]) -> Vec<ClefMark> {
    let mut out = Vec::new();
    let mut pending: Option<String> = None;
    for it in items {
        match it {
            Asm::Attr(RANK_KEY, Item::Key(k)) => {
                pending = Some(format!("{} {}", pitch_what(&k.tonic), k.mode));
            }
            Asm::Ref(_, label) => {
                if let Some(key) = pending.take() {
                    out.push((
                        label.to_string(),
                        Frac::ZERO,
                        std::cmp::Reverse(Frac::ZERO),
                        key,
                    ));
                }
            }
            _ => {}
        }
    }
    out
}

/// The places (`stream.label`) where a stream of one staff sets another value than an earlier
/// stream of that staff at the same place, with `code`.
fn differing<'c>(streams: &[(&str, &[ClefMark])], code: &'c str) -> Vec<(String, &'c str)> {
    let mut given: HashMap<(&str, Frac, std::cmp::Reverse<Frac>), &str> = HashMap::new();
    let mut out = Vec::new();
    for (stream, marks) in streams {
        // The last one at a place counts, as in the front.
        let mut own: BTreeMap<(&str, Frac, std::cmp::Reverse<Frac>), &str> = BTreeMap::new();
        for (label, t, grace, value) in marks.iter() {
            own.insert((label.as_str(), *t, *grace), value.as_str());
        }
        for ((label, t, grace), value) in own {
            match given.get(&(label, t, grace)) {
                Some(&other) if other != value => out.push((format!("{stream}.{label}"), code)),
                Some(_) => {}
                None => {
                    given.insert((label, t, grace), value);
                }
            }
        }
    }
    out
}

/// The clef or tempo items written inside `items` with their onsets, as `pick` gives their
/// value, the music starting at `start` and running at `scale` (inside tuplets); returns where
/// the music ends. `None` on overflow.
fn attr_onsets(
    items: &[Item],
    start: Frac,
    scale: Frac,
    pick: &dyn Fn(&Item) -> Option<String>,
    out: &mut Vec<(Frac, String)>,
) -> Option<Frac> {
    let mut t = start;
    for it in items {
        if let Some(v) = pick(it) {
            out.push((t, v));
            continue;
        }
        match it {
            Item::Seq(g) => t = attr_onsets(&g.items, t, scale, pick, out)?,
            Item::Sim(g) => {
                let mut end = t;
                for branch in g.items.split(|i| matches!(i, Item::VoiceSep(_))) {
                    end = end.max(attr_onsets(branch, t, scale, pick, out)?);
                }
                t = end;
            }
            Item::Tuplet(tu) => {
                let ratio =
                    Frac::new(i128::from(tu.ratio[1].get()), i128::from(tu.ratio[0].get()))?;
                t = attr_onsets(&tu.items, t, scale.checked_mul(ratio)?, pick, out)?;
            }
            Item::Grace(_) => {}
            other => t = t.checked_add(item_length(other).ok()?.checked_mul(scale)?)?,
        }
    }
    Some(t)
}

/// Read exact grace phases without normalizing the source through the exporter. Each
/// command keeps its written boundary; durations are accumulated backwards per branch.
type StaffChange = (Frac, Frac, u8, String);
fn staff_state_onsets(
    items: &[Item],
    pick: &dyn Fn(&Item) -> Option<String>,
) -> Option<(Frac, Frac, Vec<StaffChange>)> {
    #[derive(Default)]
    struct Walk {
        graces: Vec<(Frac, u8, Frac)>,
        commands: Vec<(Frac, u8, usize, String)>,
    }
    impl Walk {
        fn items(
            &mut self,
            items: &[Item],
            mut t: Frac,
            scale: Frac,
            branch: u8,
            grace: bool,
            pick: &dyn Fn(&Item) -> Option<String>,
        ) -> Option<Frac> {
            for it in items {
                if let Some(value) = pick(it) {
                    self.commands.push((t, branch, self.graces.len(), value));
                    continue;
                }
                match it {
                    Item::Seq(g) => t = self.items(&g.items, t, scale, branch, grace, pick)?,
                    Item::Sim(g) => {
                        let mut end = t;
                        for (i, voice) in g
                            .items
                            .split(|i| matches!(i, Item::VoiceSep(_)))
                            .enumerate()
                        {
                            end = end.max(self.items(voice, t, scale, i as u8 + 1, grace, pick)?);
                        }
                        t = end;
                    }
                    Item::Tuplet(tu) => {
                        let ratio = Frac::new(
                            i128::from(tu.ratio[1].get()),
                            i128::from(tu.ratio[0].get()),
                        )?;
                        t = self.items(
                            &tu.items,
                            t,
                            scale.checked_mul(ratio)?,
                            branch,
                            grace,
                            pick,
                        )?;
                    }
                    Item::Grace(g) => {
                        self.items(&g.items, t, scale, branch, true, pick)?;
                    }
                    other => {
                        let len = item_length(other).ok()?.checked_mul(scale)?;
                        if grace {
                            if !len.is_zero() {
                                self.graces.push((t, branch, len));
                            }
                        } else {
                            t = t.checked_add(len)?;
                        }
                    }
                }
            }
            Some(t)
        }
    }
    let mut w = Walk::default();
    let end = w.items(items, Frac::ZERO, Frac::int(1), 0, false, pick)?;
    let mut phases = BTreeMap::new();
    for (at, branch, grace) in w.graces.iter_mut().rev() {
        let value = phases.entry((*at, *branch)).or_insert(Frac::ZERO);
        *value = value.checked_add(*grace)?;
        *grace = *value;
    }
    let first = w
        .graces
        .iter()
        .filter(|(at, _, _)| at.is_zero())
        .map(|(_, _, g)| *g)
        .max()
        .unwrap_or(Frac::ZERO);
    let changes = w
        .commands
        .into_iter()
        .map(|(at, branch, before, value)| {
            let grace = w
                .graces
                .iter()
                .skip(before)
                .filter(|(t, b, _)| *t == at && (branch == 0 || *b == branch))
                .map(|(_, _, g)| *g)
                .max()
                .unwrap_or(Frac::ZERO);
            (at, grace, branch, value)
        })
        .collect();
    Some((end, first, changes))
}

/// A `\tempo` as the front compares two of them, for [`attr_onsets`].
fn tempo_value(it: &Item) -> Option<String> {
    match it {
        Item::Tempo(t) => Some(format!("{t:?}")),
        _ => None,
    }
}

/// A tempo at a place, from [`Checker::tempo_marks`]: the bar label and onset it acts at, what
/// it sets, and the label of the bar it is written in (the bar it acts at, for one in the
/// assembly).
type TempoMark = (String, Frac, String, String);

/// The places (`stream.label`, the bar it is written in) where a stream gives another tempo
/// than one given before at the same moment, by an earlier stream or by itself
/// (`tempo.differs`).
fn tempo_conflicts(streams: &[(&str, Vec<TempoMark>)]) -> Vec<String> {
    let mut given: HashMap<(&str, Frac), &str> = HashMap::new();
    let mut out: Vec<String> = Vec::new();
    for (stream, marks) in streams {
        for (label, t, value, written) in marks {
            match given.get(&(label.as_str(), *t)) {
                Some(&other) if other != value => {
                    let at = format!("{stream}.{written}");
                    if !out.contains(&at) {
                        out.push(at);
                    }
                }
                Some(_) => {}
                None => {
                    given.insert((label.as_str(), *t), value.as_str());
                }
            }
        }
    }
    out
}

/// The bar references in `items`, repeats and groups included.
fn bar_refs_in(items: &[Item]) -> usize {
    let mut n = 0;
    for it in items {
        crate::transforms::tree::walk(it, &mut |x| {
            if matches!(x, Item::BarRef(_)) {
                n += 1;
            }
        });
    }
    n
}

/// Whether two repeats of an assembly share a sign: a start sign (`|:`, at the first bar of a
/// repeat's body) or a closing sign (`:|`, after its body when it has no endings, else after
/// each ending but the last, and after a lone ending), placed by the number of bar references
/// before it. Only nested repeats can: an inner one starting on the outer body's first bar, or
/// closing at the end of the outer body (an outer repeat without endings) or of an outer ending
/// that closes.
fn shared_repeat_signs(items: &[Item]) -> bool {
    fn walk(items: &[Item], at: &mut usize, starts: &mut Vec<usize>, closes: &mut Vec<usize>) {
        for it in items {
            match it {
                Item::BarRef(_) => *at += 1,
                Item::Seq(g) => walk(&g.items, at, starts, closes),
                Item::Repeat(r) => {
                    starts.push(*at);
                    walk(std::slice::from_ref(&*r.music), at, starts, closes);
                    let alts = r.alternatives.as_deref().unwrap_or(&[]);
                    if alts.is_empty() {
                        closes.push(*at);
                    }
                    for (i, a) in alts.iter().enumerate() {
                        walk(std::slice::from_ref(a), at, starts, closes);
                        // A lone ending is played on every pass and closes with the sign.
                        if i + 1 < alts.len() || alts.len() == 1 {
                            closes.push(*at);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let (mut at, mut starts, mut closes) = (0, Vec::new(), Vec::new());
    walk(items, &mut at, &mut starts, &mut closes);
    let twice = |v: &mut Vec<usize>| {
        let n = v.len();
        v.sort_unstable();
        v.dedup();
        v.len() < n
    };
    twice(&mut starts) || twice(&mut closes)
}

/// Whether the last item of `items` (inside `{ }`, after comments and `|`) is a `\bar`.
fn ends_in_bar_line(items: &[Item]) -> bool {
    let last = items
        .iter()
        .rev()
        .find(|i| !matches!(i, Item::Comment(_) | Item::Barcheck(_)));
    match last {
        Some(Item::Barline(_)) => true,
        Some(Item::Seq(g)) => ends_in_bar_line(&g.items),
        _ => false,
    }
}

/// A `\clef percussion`.
fn percussion(it: &Item) -> bool {
    matches!(it, Item::Clef(c) if c.value.trim_matches('"') == "percussion")
}

/// The first assembly of the score, which holds tempo and marks.
struct Lead<'n> {
    name: Option<&'n str>,
    /// Head rank and references before each tempo and mark.
    marks: HashSet<(u8, usize)>,
    /// The meter an assembly begins with.
    meter: Option<(i128, i128)>,
}

/// The length a bar must have and where the assembly `name` gives it.
#[derive(Clone, Copy)]
struct Meter<'n> {
    name: &'n str,
    bar: Frac,
    /// The `\time` as written; `None` before the first one.
    written: Option<(i128, i128)>,
    /// The front reads the `\time`.
    possible: bool,
}

/// Whether the text up to the next definition or `\score` closes more groups than it opens.
fn closes_too_often(toks: &[Token]) -> bool {
    let mut depth = 0usize;
    for (k, t) in toks.iter().enumerate() {
        if k > 0 && t.nl && (is_command(t, r"\score") || definition(&toks[k..]).is_some()) {
            return false;
        }
        match t.kind {
            Kind::BraceOpen | Kind::SimOpen => depth += 1,
            Kind::BraceClose | Kind::SimClose if depth == 0 => return true,
            Kind::BraceClose | Kind::SimClose => depth -= 1,
            _ => {}
        }
    }
    false
}

/// A text with a line break, which has a quote too few, or a quote behind a backslash.
fn odd_quote(t: &Token) -> bool {
    t.kind == Kind::String && t.text.contains('\n')
        || t.kind == Kind::Reference && t.text.starts_with("\\\"")
}

/// The codes of errors that follow from a definition that was not read.
fn follows_unread(code: &str) -> bool {
    matches!(
        code,
        "asm.coverage"
            | "asm.order"
            | "asm.shape"
            | "asm.undefined"
            | "asm.unreferenced"
            | "bar.grouping"
            | "bar.labels"
            | "bar.placement"
            | "file.order"
    )
}

/// The first bar reference of `it`, as written without its backslash.
fn first_bar_ref(it: &Item) -> Option<String> {
    let mut found = None;
    crate::transforms::tree::walk(it, &mut |x| {
        if let (Item::BarRef(r), None) = (x, &found) {
            found = Some(format!("{}.{}", r.stream, r.label));
        }
    });
    found
}

/// The message for a repeat in `items` with an ending without braces of its own (`\alternative { \mel.2 |
/// \mel.3 | }`), which makes each of its items an ending.
fn bare_endings(items: &[Item]) -> Option<String> {
    let mut found = None;
    for it in items {
        crate::transforms::tree::walk(it, &mut |x| {
            let (Item::Repeat(r), None) = (x, &found) else {
                return;
            };
            let alts = r.alternatives.as_deref().unwrap_or(&[]);
            if alts
                .iter()
                .all(|a| matches!(a, Item::Seq(_) | Item::Comment(_)))
            {
                return;
            }
            let mut endings = Vec::new();
            for alt in alts {
                let mut refs = Vec::new();
                crate::transforms::tree::walk(alt, &mut |y| {
                    if let Item::BarRef(b) = y {
                        refs.push(format!("{}.{}", b.stream, b.label));
                    }
                });
                endings.push(refs);
            }
            endings.retain(|refs| !refs.is_empty());
            found = Some(explain::endings(&endings));
        });
    }
    found
}

/// The length of `items`; `turned` reads the ratio of a `\tuplet 2/3` as 3/2.
fn total(items: &[Item], turned: bool) -> Option<Frac> {
    let one = |it: &Item| match it {
        Item::Tuplet(t) if turned && t.ratio[0] < t.ratio[1] => {
            let ratio = Frac::new(i128::from(t.ratio[0].get()), i128::from(t.ratio[1].get()))?;
            total(&t.items, true)?.checked_mul(ratio)
        }
        _ => item_length(it).ok(),
    };
    items
        .iter()
        .try_fold(Frac::ZERO, |sum, it| sum.checked_add(one(it)?))
}

/// Numerator and denominator of a `\time` as written.
fn written_time(it: &Item) -> Option<(i128, i128)> {
    let value = match it {
        Item::Time(t) => t.value.as_str(),
        Item::Verbatim(v) => v.lily.split_whitespace().last()?,
        _ => return None,
    };
    let (n, d) = value.split_once('/')?;
    Some((n.trim().parse().ok()?, d.trim().parse().ok()?)).filter(|(_, d)| *d > 0)
}

/// The bar length of a typed or placeholder `\time`.
fn time_fraction(it: &Item) -> Option<Frac> {
    match it {
        Item::Time(t) => fraction(&t.value),
        Item::Verbatim(v) => v.lily.split_whitespace().last().and_then(fraction),
        _ => None,
    }
}

fn fraction(s: &str) -> Option<Frac> {
    let (n, d) = s.split_once('/')?;
    Frac::new(n.trim().parse().ok()?, d.trim().parse().ok()?)
}

/// A top-level definition at the start of `toks`: `name = …` or `name.label = …`, with the
/// tokens it takes up to the `=`. The label is the glued words and digits after the dot
/// (`upper.12a`, `upper.x`).
pub(crate) fn definition(toks: &[Token]) -> Option<(String, Option<String>, usize)> {
    let nameish = |t: &Token| matches!(t.kind, Kind::Word | Kind::Note | Kind::Rest | Kind::String);
    let first = toks.first().filter(|t| nameish(t))?;
    let name = first.text.trim_matches('"').to_string();
    if toks.get(1).is_some_and(|t| t.kind == Kind::Equals) {
        return Some((name, None, 2));
    }
    if toks.get(1).is_some_and(|t| t.kind == Kind::Dot && !t.space) {
        let parts = toks[2..]
            .iter()
            .take_while(|t| !t.space && crate::read::is_label_part(t))
            .count();
        if parts > 0 && toks.get(2 + parts).is_some_and(|t| t.kind == Kind::Equals) {
            let label: String = toks[2..2 + parts].iter().map(|t| t.text.as_str()).collect();
            return Some((name, Some(label), 3 + parts));
        }
    }
    None
}

/// The first voice of a `<< { } \\ { } >>` in `items` that ends before the longest voice of its
/// group: its number, its length and the longest length.
fn short_voice(items: &[Item]) -> Option<(usize, Frac, Frac)> {
    let mut found = None;
    for it in items {
        crate::transforms::tree::walk(it, &mut |x| {
            let (Item::Sim(group), None) = (x, &found) else {
                return;
            };
            if !group.items.iter().any(|i| matches!(i, Item::VoiceSep(_))) {
                return;
            }
            let voices = group.items.iter().filter(|i| matches!(i, Item::Seq(_)));
            let Ok(lengths) = voices.map(item_length).collect::<Result<Vec<_>, _>>() else {
                return;
            };
            let longest = lengths.iter().copied().max().unwrap_or(Frac::ZERO);
            let short = lengths.iter().position(|l| *l < longest);
            found = short.map(|k| (k + 1, lengths[k], longest));
        });
    }
    found
}

/// The length of each voice of a bar that is one `<< { } \\ { } >>`.
fn voice_lengths(items: &[Item]) -> Vec<Frac> {
    let [Item::Sim(g)] = non_comment(items).as_slice() else {
        return Vec::new();
    };
    let voices = g.items.iter().filter(|i| matches!(i, Item::Seq(_)));
    voices.filter_map(|v| item_length(v).ok()).collect()
}

fn var_kind(value: &Item) -> VarKind {
    match value {
        Item::Lyrics(l) if l.keyword.is_none() => VarKind::Lyrics,
        Item::Seq(_) | Item::Mode(_) if refs_bars(value) => VarKind::Assembly,
        _ => VarKind::Other,
    }
}

fn refs_bars(it: &Item) -> bool {
    match it {
        Item::BarRef(_) => true,
        Item::Seq(g) | Item::Sim(g) => g.items.iter().any(refs_bars),
        Item::Repeat(r) => refs_bars(&r.music) || r.alternatives.iter().flatten().any(refs_bars),
        Item::Mode(md) => refs_bars(&md.music),
        _ => false,
    }
}

/// Whether `it` holds a timed event (note, rest, chord, spacer).
fn timed(it: &Item) -> bool {
    match it {
        Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_) => true,
        Item::Tuplet(t) => t.items.iter().any(timed),
        Item::Grace(g) => g.items.iter().any(timed),
        Item::AfterGrace(a) => timed(&a.main) || a.items.iter().any(timed),
        Item::Sim(g) | Item::Seq(g) => g.items.iter().any(timed),
        // The music of a context the front does not draw is that context's error
        // (`staff.context`), not music outside the bars.
        Item::Context(c) => {
            (DRAWN_CONTEXTS.contains(&c.context.as_str()) || c.context == "DrumVoice")
                && timed(&c.music)
        }
        Item::Repeat(r) => timed(&r.music) || r.alternatives.iter().flatten().any(timed),
        Item::Lyricsto(l) => timed(&l.music),
        Item::Addlyrics(a) => timed(&a.music),
        Item::Mode(md) => timed(&md.music),
        _ => false,
    }
}

/// What post-events after a `\tuplet` group stand on: its last event, as the front reads them
/// (`front.rs ends_in_event`). `None` for a group that does not end in an event: the front
/// refuses post-events there.
fn last_event_on(items: &[Item]) -> Option<PostsOn> {
    let last = items
        .iter()
        .rev()
        .find(|i| !matches!(i, Item::Comment(_) | Item::Barcheck(_)));
    match last {
        Some(Item::Note(_) | Item::Chord(_)) => Some(PostsOn::Sounding),
        Some(Item::Rest(_)) => Some(PostsOn::Rest),
        Some(Item::Skip(_)) => Some(PostsOn::Spacer),
        Some(Item::Mrest(_)) => Some(PostsOn::FullRest),
        Some(Item::Tuplet(t)) => last_event_on(&t.items),
        Some(Item::Seq(g)) => last_event_on(&g.items),
        _ => None,
    }
}

/// The first command word of `lily` (`\finger` in `^\finger \markup { 4 }`).
fn first_command(lily: &str) -> &str {
    let Some(k) = lily.find('\\') else {
        return "";
    };
    let rest = &lily[k + 1..];
    let end = rest
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(rest.len());
    &lily[k..k + 1 + end]
}

/// The command that writes a typed directive, as `what`.
fn command_word(it: &Item) -> &'static str {
    match it {
        Item::Clef(_) => r"\clef",
        Item::Key(_) => r"\key",
        Item::Time(_) => r"\time",
        Item::Tempo(_) => r"\tempo",
        Item::Partial(_) => r"\partial",
        Item::Barline(_) => r"\bar",
        Item::Mark(_) => r"\mark",
        _ => "",
    }
}

/// Whether `count` repetitions of `parts` notes of value `d` last one note value from a breve
/// to a 128th with at most three dots (`front.rs tremolo`).
fn one_value(d: &m::Duration, count: i64, parts: usize) -> bool {
    let Some(total) = dur_value(d)
        .and_then(|v| v.checked_mul(Frac::int(i128::from(count))))
        .and_then(|v| v.checked_mul(Frac::int(parts as i128)))
    else {
        return false;
    };
    (-1..=7_i32).any(|base| {
        (0..=3_u32).any(|dots| {
            let plain = if base < 0 {
                Frac::int(2)
            } else {
                Frac::new(1, 1_i128 << base).expect("a power of two")
            };
            let dotted = Frac::new((1_i128 << (dots + 1)) - 1, 1_i128 << dots).expect("dots");
            plain.checked_mul(dotted) == Some(total)
        })
    })
}

/// Whether a bar sounds: it holds a note or chord.
fn sounds(items: &[Item]) -> bool {
    items.iter().any(|it| match it {
        Item::Note(_) | Item::Chord(_) => true,
        Item::Tuplet(t) => sounds(&t.items),
        Item::Grace(g) => sounds(&g.items),
        Item::AfterGrace(a) => sounds(std::slice::from_ref(&*a.main)) || sounds(&a.items),
        Item::Sim(g) | Item::Seq(g) => sounds(&g.items),
        Item::Repeat(r) => sounds(std::slice::from_ref(&*r.music)),
        Item::Mode(md) => sounds(std::slice::from_ref(&*md.music)),
        _ => false,
    })
}

/// The first variable a context shows (`\new Staff \upper` -> `upper`), for placing issues.
fn first_ref(it: &Item) -> Option<String> {
    match it {
        Item::Ref(r) => Some(r.name.clone()),
        Item::Sim(g) | Item::Seq(g) => g.items.iter().find_map(first_ref),
        Item::Context(c) => first_ref(&c.music),
        Item::Lyricsto(l) => first_ref(&l.music),
        _ => None,
    }
}

/// The 1-based line of each bar variable (`stream.label`) and top-level variable of `text`,
/// read from its tokens (for placing issues in a text the model does not keep lines of).
pub(crate) fn bar_lines(text: &str) -> HashMap<String, u32> {
    let toks = ariolos_lex::tokenize(text);
    let lines = LineIndex::new(text);
    let mut out = HashMap::new();
    let mut depth = 0usize;
    for (i, t) in toks.iter().enumerate() {
        match t.kind {
            Kind::BraceOpen | Kind::SimOpen => depth += 1,
            Kind::BraceClose | Kind::SimClose => {
                depth = depth.saturating_sub(1);
            }
            _ if depth == 0 => {
                if let Some((name, label, _)) = definition(&toks[i..]) {
                    let key = match label {
                        Some(l) => format!("{name}.{l}"),
                        None => name,
                    };
                    out.entry(key).or_insert_with(|| lines.line(t.start));
                }
            }
            _ => {}
        }
    }
    out
}
