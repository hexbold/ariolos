//! Token classes, word tables and the small text rules of the parser: which characters count
//! as whitespace, a final newline after a name, and integers in any Unicode decimal digits.

use ariolos_lex::{words, Class, Kind, Mode, Token};

// ---- token classes ----------------------------------------------------------------------------

/// `{` or `<<`: the openers that bound a value.
pub fn is_open(t: &Token) -> bool {
    matches!(t.kind, Kind::BraceOpen | Kind::SimOpen)
}

pub fn is_close(t: &Token) -> bool {
    matches!(t.kind, Kind::BraceClose | Kind::SimClose)
}

pub fn is_comment(t: &Token) -> bool {
    t.kind.is_comment()
}

/// The end of the music in `{ }`.
pub fn closes_braces(t: &Token) -> bool {
    t.kind == Kind::BraceClose
}

/// The end of one voice of `<< >>`.
pub fn ends_voice(t: &Token) -> bool {
    matches!(t.kind, Kind::SimClose | Kind::VoiceSeparator)
}

/// The end of the music of a `\score` block, or one of its output blocks.
pub fn ends_score_music(t: &Token) -> bool {
    t.kind == Kind::BraceClose
        || is_command(t, "layout")
        || is_command(t, "midi")
        || is_command(t, "header")
}

/// A string, Scheme expression or markup: one token that is a whole value.
pub fn is_arg(t: &Token) -> bool {
    matches!(t.kind, Kind::Scheme | Kind::String | Kind::Markup)
}

/// `<<` of drum, chord or lyric music, which the editor's model does not read.
pub fn is_mode_sim(t: &Token) -> bool {
    t.kind == Kind::SimOpen && matches!(t.mode, Mode::Drum | Mode::Chord | Mode::Lyric)
}

/// The backslash word `\name`.
pub fn is_command(t: &Token, name: &str) -> bool {
    t.kind == Kind::Command && t.name() == name
}

/// A command that may stand alone as music: a defined backslash word that is not a dynamic,
/// an articulation, a key mode, a unit, a context definition or a block word.
pub fn is_plain_command(t: &Token) -> bool {
    let name = t.name();
    t.kind == Kind::Command
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && !t.is(Class::Dynamic)
        && !t.is(Class::Articulation)
        && !t.is(Class::KeyMode)
        && !t.is(Class::Unit)
        && !words::is(name, Class::ContextName)
        && !Mode::entered_by(&t.text).is_some_and(Mode::is_block)
}

/// `\=`, `\[`, `\]` and the other backslash marks that are no dynamics: the editor's model
/// has none of them.
pub fn is_backslash_mark(t: &Token) -> bool {
    t.kind == Kind::Command
        && !t.name().starts_with(|c: char| c.is_ascii_alphabetic())
        && !t.is(Class::Dynamic)
}

/// The head of a property command: `\override`, `\revert`, `\set`, `\unset`, `\tweak`, `\omit`.
pub fn is_override_head(t: &Token) -> bool {
    t.kind == Kind::Command
        && matches!(
            t.name(),
            "override" | "revert" | "set" | "unset" | "tweak" | "omit"
        )
}

/// `\once`, `\temporary`, `\single`, `\undo`: prefixes of a property command.
pub fn is_prefix(t: &Token) -> bool {
    t.kind == Kind::Command && matches!(t.name(), "once" | "temporary" | "single" | "undo")
}

/// A part of a name or property path: words, dots and numbers (`Staff.TimeSignature.stencil`,
/// `rh.1`; in lyrics a whole path is one syllable).
pub fn is_name_part(t: &Token) -> bool {
    matches!(
        t.kind,
        Kind::Word
            | Kind::Dot
            | Kind::Number
            | Kind::Note
            | Kind::Rest
            | Kind::ChordRepeat
            | Kind::Syllable
    )
}

/// A percussion note's name in drum music. Any bare word there is read as one.
pub fn is_drum_head(t: &Token) -> bool {
    t.mode == Mode::Drum && matches!(t.kind, Kind::Note | Kind::Word)
}

/// A pitch's note name. A bare word where a note may stand is read as one too, so that an
/// unknown note name is reported as such.
pub fn is_pitch_head(t: &Token) -> bool {
    match t.kind {
        Kind::Note => t.mode != Mode::Drum,
        Kind::Word => matches!(t.mode, Mode::Note | Mode::Chord),
        _ => false,
    }
}

/// `<` that opens a chord (in figure music it opens a figure group).
pub fn is_chord_open(t: &Token) -> bool {
    t.kind == Kind::AngleOpen && t.mode != Mode::Figure
}

/// A run of ASCII digits, the only number form an integer argument takes.
pub fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// A whole number: the digits of `\tempo 4 = 72`, a repeat count, a tremolo.
pub fn is_integer(t: &Token) -> bool {
    t.kind == Kind::Number && is_digits(&t.text)
}

/// A length: the digits after a note, rest or chord, `\breve` `\longa` `\maxima`, or the
/// digits of a length that stands alone or follows a command (`4`, `\skip 8`).
pub fn is_length(t: &Token) -> bool {
    t.kind == Kind::Duration || is_integer(t)
}

pub fn is_dynamic(t: &Token) -> bool {
    t.is(Class::Dynamic)
}

pub fn is_articulation(t: &Token) -> bool {
    t.is(Class::Articulation)
}

/// A post-event written as one token: tie, slur, phrasing slur, beam, dynamic, articulation.
pub fn is_post_token(t: &Token) -> bool {
    matches!(t.kind, Kind::Tie | Kind::Slur | Kind::Bracket) || is_dynamic(t) || is_articulation(t)
}

/// Tokens after which the digits of a length set LilyPond's default duration (verbatim
/// music): a note, octave or accidental mark, an octave check, a rest, `q` or a chord's `>`.
pub fn owns_length(t: &Token) -> bool {
    match t.kind {
        Kind::Note
        | Kind::Octave
        | Kind::Accidental
        | Kind::OctaveCheck
        | Kind::Rest
        | Kind::ChordRepeat => true,
        Kind::AngleClose => t.mode != Mode::Figure,
        _ => false,
    }
}

// ---- word tables ------------------------------------------------------------------------------

/// Commands taking pitch arguments, with their count (`\relative`'s is optional).
pub fn pitch_args(name: &str) -> Option<usize> {
    match name {
        // `\resetRelativeOctave p` sets the reference pitch of the `\relative` around it.
        "relative" | "fixed" | "resetRelativeOctave" => Some(1),
        "transpose" => Some(2),
        "absolute" => Some(0),
        _ => None,
    }
}

pub fn is_nav_one_arg(name: &str) -> bool {
    matches!(
        name,
        "mark"
            | "segnoMark"
            | "codaMark"
            | "sectionLabel"
            | "jump"
            | "textMark"
            | "textEndMark"
            | "instrumentSwitch"
            | "accidentalStyle"
            | "bendAfter"
            | "hide"
            | "omit"
            | "label"
            | "footnote"
            | "volta"
    )
}

pub fn nav_kind(name: &str) -> String {
    match name {
        "mark" => "mark",
        "segnoMark" => "segno",
        "codaMark" => "coda",
        "sectionLabel" => "section_label",
        "jump" => "jump",
        "textMark" | "textEndMark" => "text_mark",
        "instrumentSwitch" => "instrument",
        "accidentalStyle" => "accidental_style",
        "bendAfter" => "bend",
        "ottava" => "ottava",
        _ => return format!("command:{name}"),
    }
    .to_string()
}

pub fn abbreviation(text: &str) -> Option<&'static str> {
    Some(match text {
        "." => "staccato",
        ">" => "accent",
        "-" => "tenuto",
        "^" => "marcato",
        "+" => "stopped",
        "!" => "staccatissimo",
        "_" => "portato",
        _ => return None,
    })
}

/// Names of a crescendo or decrescendo start or end; LilyPond reads `\endcresc`, `\enddim`
/// and `\enddecresc` as `\!`, like `\endcr` and `\enddecr`.
pub fn is_hairpin(name: &str) -> bool {
    matches!(
        name,
        "<" | ">"
            | "!"
            | "cr"
            | "decr"
            | "cresc"
            | "decresc"
            | "dim"
            | "endcr"
            | "enddecr"
            | "endcresc"
            | "enddim"
            | "enddecresc"
    )
}

pub fn is_post_command(name: &str) -> bool {
    matches!(
        name,
        "arpeggio"
            | "glissando"
            | "startTrillSpan"
            | "stopTrillSpan"
            | "sustainOn"
            | "sustainOff"
            | "sostenutoOn"
            | "sostenutoOff"
            | "unaCorda"
            | "treCorde"
            | "laissezVibrer"
            | "repeatTie"
            | "noBeam"
            | "startTextSpan"
            | "stopTextSpan"
            | "harmonic"
            | "startGroup"
            | "stopGroup"
            | "espressivo"
            | "flageolet"
            | "snappizzicato"
            | "halfopen"
            | "open"
            | "stopped"
            | "fermata"
            | "shortfermata"
            | "longfermata"
            | "verylongfermata"
            | "trill"
            | "prall"
            | "mordent"
            | "turn"
            | "reverseturn"
            | "prallprall"
            | "prallmordent"
            | "upprall"
            | "downprall"
            | "upmordent"
            | "downmordent"
            | "lineprall"
            | "pralldown"
            | "prallup"
            | "segno"
            | "coda"
            | "varcoda"
            | "upbow"
            | "downbow"
            | "thumb"
            | "lheel"
            | "rheel"
            | "ltoe"
            | "rtoe"
            | "accent"
            | "staccato"
            | "staccatissimo"
            | "tenuto"
            | "portato"
            | "marcato"
            | "signumcongruentiae"
            | "ictus"
            | "accentus"
            | "circulus"
            | "semicirculus"
            | "startMeasureCount"
            | "stopMeasureCount"
            | "cresc"
            | "dim"
            | "decresc"
            | "breakDynamicSpan"
    )
}

pub fn is_musical_command(name: &str) -> bool {
    matches!(
        name,
        "breathe"
            | "fine"
            | "section"
            | "autoBeamOff"
            | "autoBeamOn"
            | "caesura"
            | "markLengthOn"
            | "markLengthOff"
    )
}

pub fn is_layout_command(name: &str) -> bool {
    matches!(
        name,
        "voiceOne"
            | "voiceTwo"
            | "voiceThree"
            | "voiceFour"
            | "oneVoice"
            | "stemUp"
            | "stemDown"
            | "stemNeutral"
            | "slurUp"
            | "slurDown"
            | "slurNeutral"
            | "tieUp"
            | "tieDown"
            | "tieNeutral"
            | "dynamicUp"
            | "dynamicDown"
            | "dynamicNeutral"
            | "phrasingSlurUp"
            | "phrasingSlurDown"
            | "phrasingSlurNeutral"
            | "tupletUp"
            | "tupletDown"
            | "tupletNeutral"
            | "break"
            | "noBreak"
            | "pageBreak"
            | "noPageBreak"
            | "mergeDifferentlyDottedOn"
            | "mergeDifferentlyDottedOff"
            | "mergeDifferentlyHeadedOn"
            | "mergeDifferentlyHeadedOff"
            | "numericTimeSignature"
            | "defaultTimeSignature"
            | "compressEmptyMeasures"
            | "expandEmptyMeasures"
            | "tiny"
            | "small"
            | "normalsize"
            | "teeny"
            | "large"
            | "huge"
            | "hideNotes"
            | "unHideNotes"
            | "shiftOn"
            | "shiftOnn"
            | "shiftOnnn"
            | "shiftOff"
            | "showStaffSwitch"
            | "hideStaffSwitch"
            | "easyHeadsOn"
            | "easyHeadsOff"
            | "improvisationOn"
            | "improvisationOff"
            | "xNotesOn"
            | "xNotesOff"
            | "harmonicsOn"
            | "harmonicsOff"
            | "arpeggioArrowUp"
            | "arpeggioArrowDown"
            | "arpeggioNormal"
            | "arpeggioBracket"
            | "arpeggioParenthesis"
            | "textLengthOn"
            | "textLengthOff"
            | "slurDashed"
            | "slurDotted"
            | "slurSolid"
            | "tieDashed"
            | "tieDotted"
            | "tieSolid"
            | "accidentalStyle"
            | "cadenzaOff"
            | "bassFigureStaffAlignmentDown"
            | "endSpanners"
            | "crescTextCresc"
            | "dimTextDim"
            | "crescHairpin"
            | "dimHairpin"
            | "dimTextDecresc"
            | "dimTextDecr"
            | "sustainUp"
            | "germanChords"
            | "semiGermanChords"
            | "italianChords"
            | "frenchChords"
            | "powerChords"
            | "pointAndClickOff"
            | "pointAndClickOn"
            | "partCombineApart"
            | "partCombineChords"
            | "partCombineUnisono"
            | "partCombineSoloI"
            | "partCombineSoloII"
            | "partCombineAutomatic"
            | "stopStaff"
            | "startStaff"
            | "ignoreMelismata"
            | "melisma"
            | "melismaEnd"
    )
}

pub fn is_level3_function(name: &str) -> bool {
    matches!(
        name,
        "relative"
            | "fixed"
            | "absolute"
            | "transpose"
            | "repeat"
            | "scaleDurations"
            | "shiftDurations"
            | "cadenzaOn"
            | "tag"
            | "keepWithTag"
            | "removeWithTag"
            | "pushToTag"
            | "appendToTag"
            | "void"
            | "unfoldRepeats"
            | "partCombine"
            | "partcombine"
            | "parallelMusic"
            | "quoteDuring"
            | "cueDuring"
            | "cueDuringWithClef"
            | "tagGroup"
            | "displayMusic"
            | "displayLilyMusic"
            | "applyMusic"
            | "musicMap"
            | "retrograde"
            | "inversion"
            | "modalTranspose"
            | "modalInversion"
            | "invertChords"
            | "alternative"
            | "volta"
            | "unfolded"
            | "chordRepeats"
            | "set-octavation"
            | "autoChange"
            | "autochange"
            | "new"
            | "context"
            | "include"
            | "grace_in_grace"
    )
}

/// The placeholder kind of a level-2 construct.
pub fn verbatim_kind(head: &str) -> &'static str {
    match head {
        "\\override" | "\\revert" | "\\once" | "\\omit" | "\\hide" | "\\undo" | "\\temporary"
        | "\\single" | "\\shape" => "override",
        "\\set" | "\\unset" => "set",
        "\\tweak" => "tweak",
        "\\after" => "after",
        "\\footnote" => "footnote",
        "\\parenthesize" => "parenthesize",
        "\\markup" => "markup",
        "\\textMark" => "text_mark",
        "\\jump" => "jump",
        "\\sectionLabel" => "section_label",
        "\\transposition" => "transposition",
        "\\instrumentSwitch" => "instrument",
        "\\accidentalStyle" => "accidental_style",
        "\\bendAfter" => "bend",
        "\\stringTuning" => "tuning",
        "\\time" => "time_grouping",
        _ => "override",
    }
}

// ---- whitespace and slices -------------------------------------------------------------------------

/// Whitespace: Unicode `White_Space` plus the separators U+001C to U+001F.
pub fn is_space(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | '\u{1c}'..='\u{20}' | '\u{85}' | '\u{a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

pub fn trim_space(s: &str) -> &str {
    s.trim_matches(is_space)
}

pub fn trim_space_end(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// Everything after the first character.
pub fn after_first(s: &str) -> &str {
    let mut chars = s.chars();
    chars.next();
    chars.as_str()
}

/// `s` without its first `start` and last `end_cut` characters; empty if it is shorter.
fn cut_chars(s: &str, start: usize, end_cut: usize) -> &str {
    let n = s.chars().count();
    if n < start + end_cut {
        return "";
    }
    let begin = s.char_indices().nth(start).map_or(s.len(), |(b, _)| b);
    let finish = s
        .char_indices()
        .nth(n - end_cut)
        .map_or(s.len(), |(b, _)| b);
    &s[begin..finish]
}

/// The text of a quoted string as LilyPond 2.26's lexer reads it
/// (`lexer.ll`, `escaped_char`): `\n` is a line feed, `\t` a tab, `\\` `\"` `\'` the
/// character after the backslash; any other backslash stays, and the character after it is
/// read as usual (`"a\xb"` is `a\xb`). [`crate::printer::quote`] writes it back.
pub fn unquote(s: &str) -> String {
    let quoted = s.len() >= 2 && s.starts_with('"') && s.ends_with('"');
    if !quoted {
        return s.to_string();
    }
    let inner = &s[1..s.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let escaped = match chars.peek() {
                Some('n') => Some('\n'),
                Some('t') => Some('\t'),
                Some(&e @ ('\\' | '"' | '\'')) => Some(e),
                _ => None,
            };
            if let Some(e) = escaped {
                out.push(e);
                chars.next();
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// A line comment as a block comment (`% x` is `%{ x %}`).
fn line_to_block(text: &str) -> String {
    let body = match text.strip_prefix('%') {
        Some(rest) => trim_space(rest),
        None => text,
    };
    if body.is_empty() {
        "%{ %}".to_string()
    } else {
        format!("%{{ {body} %}}")
    }
}

/// Tokens as one text: adjacency kept, whitespace collapsed to one space, line comments
/// turned into block comments.
pub fn join(toks: &[Token]) -> String {
    let mut out = String::new();
    for (i, t) in toks.iter().enumerate() {
        if i > 0 && t.space {
            out.push(' ');
        }
        if t.kind == Kind::LineComment {
            out.push_str(&line_to_block(&t.text));
        } else {
            out.push_str(&t.text);
        }
    }
    out
}

/// A comment's text without its delimiters, stripped (a line comment at its end only).
pub fn comment_body(t: &Token) -> String {
    if t.kind == Kind::BlockComment {
        trim_space(cut_chars(&t.text, 2, 2)).to_string()
    } else {
        trim_space_end(after_first(&t.text)).to_string()
    }
}

/// One or more characters of `class`, optionally followed by one final newline.
fn run_of(s: &str, class: impl Fn(char) -> bool) -> bool {
    let core = s.strip_suffix('\n').unwrap_or(s);
    !core.is_empty() && core.chars().all(class)
}

/// `prefix.label` with an ASCII-letter prefix and alphanumeric label.
pub fn split_bar_name(name: &str) -> Option<(&str, &str)> {
    if name.matches('.').count() != 1 {
        return None;
    }
    let (prefix, label) = name.split_once('.')?;
    (run_of(prefix, |c| c.is_ascii_alphabetic()) && run_of(label, |c| c.is_ascii_alphanumeric()))
        .then_some((prefix, label))
}

/// `\stream.label`, returning the two parts.
pub fn bar_ref(text: &str) -> Option<(&str, &str)> {
    let body = text.strip_prefix('\\')?;
    let body = body.strip_suffix('\n').unwrap_or(body);
    let (stream, label) = body.split_once('.')?;
    let ok = !stream.is_empty()
        && stream.bytes().all(|b| b.is_ascii_alphabetic())
        && !label.is_empty()
        && label.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then_some((stream, label))
}

/// Code points with decimal value 0 (Unicode 16 decimal digits, read from CPython's
/// `unicodedata`); each starts a run of ten digits, and [`scheme_int`] accepts every one of them.
const DECIMAL_ZEROS: &[u32] = &[
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0,
    0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50, 0x11D50,
    0x11DA0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0, 0x1D7CE, 0x1D7D8,
    0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950, 0x1FBF0,
];

fn decimal_value(c: char) -> Option<u32> {
    let cp = u32::from(c);
    let k = DECIMAL_ZEROS.partition_point(|&z| z <= cp);
    let zero = DECIMAL_ZEROS[k.checked_sub(1)?];
    (cp - zero < 10).then_some(cp - zero)
}

/// An integer that the model cannot hold, or a digit string that is not a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntError {
    /// Not an integer at all.
    Invalid,
    /// Beyond the target range.
    Range,
}

/// `#`, an optional `-` and one or more Unicode decimal digits, as an integer; `None` if
/// `text` has another shape.
pub fn scheme_int(text: &str) -> Option<Result<i64, IntError>> {
    let body = text.strip_prefix('#')?;
    let (negative, digits) = match body.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, body),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: i128 = 0;
    let mut overflow = false;
    for c in digits.chars() {
        let d = decimal_value(c)?;
        match value
            .checked_mul(10)
            .and_then(|v| v.checked_add(i128::from(d)))
        {
            Some(v) => value = v,
            None => overflow = true,
        }
    }
    if negative {
        value = -value;
    }
    Some(match i64::try_from(value) {
        Ok(v) if !overflow => Ok(v),
        _ => Err(IntError::Range),
    })
}

/// The integer of a run of ASCII digits (a number token's text); surrounding whitespace is
/// allowed.
pub fn ascii_int(text: &str) -> Result<u128, IntError> {
    let t = trim_space(text);
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return Err(IntError::Invalid);
    }
    t.parse::<u128>().map_err(|_| IntError::Range)
}

/// A fraction value as LilyPond variables hold one: `7/8`, `#(cons 7 8)` or
/// `#(ly:make-moment 7/8)` -> `[7, 8]`.
pub fn fraction_value(text: &str) -> Option<[i64; 2]> {
    let t = text.trim();
    let body = match t.strip_prefix("#(") {
        Some(rest) => {
            let rest = rest.strip_suffix(')')?.trim();
            rest.strip_prefix("cons")
                .or_else(|| rest.strip_prefix("ly:make-moment"))?
                .trim()
        }
        None => t,
    };
    let (a, b) = match body.split_once('/') {
        Some((a, b)) => (a, b),
        None => body.split_once(char::is_whitespace)?,
    };
    let num = |s: &str| -> Option<i64> {
        let s = s.trim();
        if s.is_empty() || s.len() > 9 || !s.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    };
    Some([num(a)?, num(b)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_rules() {
        assert_eq!(unquote("\"a\\\"b\""), "a\"b");
        assert_eq!(unquote("\"a\\\nb\""), "a\\\nb");
        assert_eq!(unquote("\"x\\\""), "x\\");
        assert_eq!(unquote("\""), "\"");
        // LilyPond's escapes; any other backslash stays.
        assert_eq!(unquote(r#""A\nB\tC\\D\'E""#), "A\nB\tC\\D'E");
        assert_eq!(unquote(r#""a\xb\q""#), "a\\xb\\q");
        assert_eq!(unquote(r#""\\n""#), "\\n");
        assert_eq!(split_bar_name("rh.12a"), Some(("rh", "12a")));
        assert_eq!(split_bar_name("rh.b\n"), Some(("rh", "b\n")));
        assert_eq!(split_bar_name("r_h.1"), None);
        assert_eq!(bar_ref("\\rh.1"), Some(("rh", "1")));
        assert_eq!(bar_ref("\\rh.1.2"), None);
        assert_eq!(scheme_int("#-8"), Some(Ok(-8)));
        assert_eq!(scheme_int("#\u{663}"), Some(Ok(3)));
        assert_eq!(scheme_int("#x"), None);
        assert_eq!(
            scheme_int("#99999999999999999999"),
            Some(Err(IntError::Range))
        );
        assert_eq!(ascii_int(" 12"), Ok(12));
        assert_eq!(cut_chars("%{x", 2, 2), "");
        assert_eq!(cut_chars("%{ a %}", 2, 2), " a ");
    }
}
