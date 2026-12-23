//! The message of one refusal, where the text says more than the code's hint can
//! (`report::hint`): which word stopped the reading of a bar, which bracket stays open, how
//! much a bar is too long, which bar an assembly leaves out.
//!
//! A message holds fixed text, numbers and short tokens of the notation ([`shown`],
//! `report::token`, `report::identifier`), never free text of the file. It names a fix only
//! where the token leaves no doubt about it (`fis` is `fs`); elsewhere it names the place and
//! the forms the notation has.

use ariolos_lex::{Kind, Mode, Token};
use ariolos_score::frac::Frac;
use ariolos_score::model::Alter;
use ariolos_score::vocab::{abbreviation_for, pitch_name};
use ariolos_score::{Category, NoteNames, Unsupported};

use crate::ir::LineIndex;
use crate::report::{fix, hint, identifier, token, Issue};
use crate::strict::{definition, V1_ARTICULATIONS, V1_DYNAMICS, V1_MODES, V1_POST_COMMANDS};

/// The commands of [`crate::strict::BAR_COMMANDS`] that stand inside a bar, and `\finger`.
const IN_BAR: &[&str] = &[
    "acciaccatura",
    "appoggiatura",
    "autoBeamOff",
    "autoBeamOn",
    "breathe",
    "caesura",
    "clef",
    "finger",
    "grace",
    "ottava",
    "repeat",
    "tempo",
    "tuplet",
];

/// What a refused token says: the token as the issue's `what`, the message, and the index of
/// the token.
pub(crate) struct Told {
    pub what: Option<String>,
    pub text: String,
    pub token: usize,
}

/// `text` when a message may show it: a [`token`] or one ASCII sign.
fn shown(text: &str) -> Option<&str> {
    let sign = text.len() == 1 && text.bytes().all(|b| b.is_ascii_punctuation());
    if sign {
        Some(text)
    } else {
        token(text)
    }
}

/// `x`, a sign that a sentence would swallow in quotes.
fn quoted(x: &str) -> String {
    if x.len() == 1 && x.bytes().all(|b| b.is_ascii_punctuation()) {
        format!("\"{x}\"")
    } else {
        x.to_string()
    }
}

/// The message for `signs` times `#` after the note `name`.
pub(crate) fn sharp_sign(name: &str, signs: usize) -> String {
    let written = format!("{name}{}", "#".repeat(signs.min(3)));
    let name = name.to_ascii_lowercase();
    let step = &name[..1];
    let halves = NoteNames::English.pitch(&name).map(|(_, halves)| halves);
    match (halves, signs) {
        (Some(0), 1) => format!("{written} is not a note name. Write {step}s for the sharp."),
        (Some(0), 2) => {
            format!("{written} is not a note name. Write {step}ss for the double sharp.")
        }
        (Some(0 | 2 | 4), _) => format!(
            "{written} is not a note name. Write {step}ss for a double sharp or {step}s for a sharp."
        ),
        _ => format!(
            "{written} is not a note name. Write one name: {step}f for the flat, {step} for the natural or {step}s for the sharp."
        ),
    }
}

/// The message for a `#` after the octave marks or the duration of a note (`f'#4`, `f'4#`).
pub(crate) fn late_sharp() -> String {
    "A # stands after the octave marks or the duration. Write the sharp in the note name as s: fs'4 is an f sharp.".to_string()
}

/// A character nobody sees: a byte order mark, a no-break space or a space without width.
fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{feff}' | '\u{a0}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{202f}'
    )
}

/// Whether `t` has an [`invisible`] character outside strings and texts.
pub(crate) fn unseen_in(t: &Token) -> bool {
    !matches!(t.kind, Kind::String | Kind::Markup | Kind::Syllable)
        && !t.kind.is_comment()
        && t.text.contains(invisible)
}

pub(crate) const BEAM_UNSURE: &str = "The beam of this bar cannot be checked while a duration in the bar is missing. Correct that first, then check again.";

/// The first token of `from..=to` that is [`unseen_in`].
fn unseen(toks: &[Token], from: usize, to: usize) -> Option<usize> {
    (from..=to.min(toks.len().checked_sub(1)?)).find(|&j| unseen_in(&toks[j]))
}

pub(crate) const UNSEEN: &str = "An invisible character stands here, such as a no-break space. Remove it and write a plain space.";

/// Index of the token that starts at code point `offset`.
pub(crate) fn token_at(toks: &[Token], offset: usize) -> Option<usize> {
    toks.binary_search_by_key(&offset, |t| t.start).ok()
}

// ---- names ---------------------------------------------------------------------------------------

/// The english name of a note written in another way: German and Dutch names (`fis`, `h`,
/// `bes`), sharps and flats as signs or `b` (`f♯`, `bb`), capitals (`F`, `Eb`). `None` for a
/// word that is no note name.
fn english_name(word: &str) -> Option<String> {
    let small = word.to_lowercase();
    let mut chars = small.chars();
    let step = chars.next().filter(|c| ('a'..='h').contains(c))?;
    let signs = chars.as_str();
    let halves = match signs {
        "" => 0,
        "#" | "♯" => 2,
        "##" | "♯♯" => 4,
        "b" | "♭" => -2,
        "bb" | "♭♭" => -4,
        _ => {
            let (step, halves) = NoteNames::Nederlands
                .pitch(&small)
                .or_else(|| NoteNames::Deutsch.pitch(&small))
                .or_else(|| NoteNames::English.pitch(&small))?;
            // No quarter tones.
            let alter = Alter::from_halves(halves).filter(|_| halves % 2 == 0)?;
            return Some(pitch_name(step, alter));
        }
    };
    let (step, _) = NoteNames::Deutsch
        .pitch(&step.to_string())
        .filter(|_| step == 'h')
        .or_else(|| NoteNames::English.pitch(&step.to_string()))?;
    Some(pitch_name(step, Alter::from_halves(halves)?))
}

/// The names of `list` closest to `word`, at most three: one letter off, or two in a longer
/// word.
fn nearest<'n>(word: &str, list: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    let word = word.to_lowercase();
    let limit = if word.len() > 4 { 2 } else { 1 };
    let mut close: Vec<(usize, &str)> = list
        .map(|n| (letters_off(&word, &n.to_lowercase()), n))
        .filter(|(d, _)| *d <= limit)
        .collect();
    close.sort_unstable();
    let best = close.first().map(|c| c.0);
    close.retain(|c| Some(c.0) == best);
    close.dedup();
    close.into_iter().take(3).map(|c| c.1).collect()
}

/// Letters to add, drop, change or swap with their neighbour between two words.
fn letters_off(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut off = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in off.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in off[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let change = off[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut least = change.min(off[i - 1][j] + 1).min(off[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(off[i - 2][j - 2] + 1);
            }
            off[i][j] = least;
        }
    }
    off[a.len()][b.len()]
}

/// `a`, `a or b`, `a, b or c`.
fn either(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} or {last}", init.join(", ")),
    }
}

/// The marks and commands of a bar closest to the unknown `name`, as strict notation writes
/// them.
fn close_commands(name: &str) -> Vec<String> {
    let known = V1_DYNAMICS
        .iter()
        .chain(V1_ARTICULATIONS)
        .chain(V1_POST_COMMANDS)
        .chain(IN_BAR);
    let near = if name.len() > 1 {
        nearest(name, known.copied())
    } else {
        // Every other letter is one letter off.
        known
            .copied()
            .filter(|n| n.eq_ignore_ascii_case(name))
            .collect()
    };
    near.into_iter()
        .map(|n| match abbreviation_for(n) {
            Some(sign) if V1_ARTICULATIONS.contains(&n) => format!("-{sign}"),
            _ => format!(r"\{n}"),
        })
        .collect()
}

/// The defined names closest to `name`, each after a backslash.
pub(crate) fn close_names<'n>(name: &str, names: impl Iterator<Item = &'n str>) -> String {
    let close: Vec<String> = nearest(
        name,
        names.filter(|n| *n != name && identifier(n).is_some()),
    )
    .into_iter()
    .map(|n| format!(r"\{n}"))
    .collect();
    either(&close)
}

// ---- bars that cannot be read ----------------------------------------------------------------------

/// Why the bar whose reading stopped at token `k` cannot be read note by note. `reason` is the
/// parser's (`TextOnlyBar::reason`), `defined` says whether a name is a variable of the file.
pub(crate) fn text_bar(
    toks: &[Token],
    k: usize,
    reason: &str,
    defined: impl Fn(&str) -> bool,
) -> Told {
    if let Some(text) = incomplete(reason) {
        // The parser stands behind the command it could not finish.
        let word = reason.split(' ').find(|w| w.starts_with('\\'));
        // `{ … } \\ { … }` without the `<< >>` around it.
        if reason.starts_with("nested { }") && loose_voices(toks, k) {
            return Told {
                what: None,
                text: LOOSE_VOICES.to_string(),
                token: k.min(toks.len().saturating_sub(1)),
            };
        }
        let k = (0..k.min(toks.len()))
            .rev()
            .take_while(|&j| toks[j].kind != Kind::Equals)
            .find(|&j| Some(toks[j].text.as_str()) == word)
            .unwrap_or(k);
        return Told {
            what: word.and_then(token).map(str::to_string),
            text: text.to_string(),
            token: k,
        };
    }
    // A length or a name is read before it is refused.
    let read = ["unsupported duration", "unknown note name", "unknown rest"];
    let k = match k.checked_sub(1) {
        Some(before) if read.iter().any(|r| reason.starts_with(r)) => before,
        // `csharp''4`: the marks after a word the lexer reads as no note.
        Some(before)
            if toks[before].kind == Kind::Word
                && toks
                    .get(k)
                    .is_some_and(|t| !t.space && matches!(t.kind, Kind::Other | Kind::Number)) =>
        {
            before
        }
        _ => k,
    };
    let Some(t) = toks.get(k) else {
        return stopped(None, k);
    };
    let before = k.checked_sub(1).map(|j| &toks[j]);
    let x = t.text.as_str();
    let what = token(x).map(str::to_string);
    if let Some(j) = unseen(toks, k.saturating_sub(1), k) {
        return Told {
            what: None,
            text: UNSEEN.to_string(),
            token: j,
        };
    }
    let glued = |kinds: &[Kind]| before.is_some_and(|b| !t.space && kinds.contains(&b.kind));
    let text = match t.kind {
        Kind::Duration | Kind::Number if reason.starts_with("unsupported duration") => {
            format!(
                r"{x} is not a duration. Write 1, 2, 4, 8, 16, 32, 64 or 128, with dots for longer notes (c'4.) and \tuplet 3/2 {{ … }} for triplets."
            )
        }
        Kind::Duration | Kind::Number if reason.ends_with("inside a chord") => {
            r"A duration stands inside a chord. Close the chord with > first and write one duration after it: <c' e' g'>4.".to_string()
        }
        Kind::Word | Kind::Note if glued(&[Kind::Direction]) => mark_word(x).unwrap_or_else(|| {
            r#"A word after -, ^ or _ needs quotes. Write a text on a note as c'4^"dolce" with the quotes."#.to_string()
        }),
        Kind::Word if t.mode == Mode::Drum => return drum_word(what, k),
        Kind::Word => word(toks, k),
        Kind::Comma => {
            r"A comma stands between notes. Separate notes with spaces only (c'4 d'4); a , right after a note name lowers it by an octave (c,4).".to_string()
        }
        Kind::Other
            if x.starts_with('\'') && glued(&[Kind::Duration, Kind::Dot, Kind::Other]) =>
        {
            "The octave marks stand after the duration. Write them before it, right after the note name: c'4 and not c4' for example.".to_string()
        }
        Kind::VoiceSeparator if innermost(&toks[..k]).is_none_or(|o| toks[o].kind != Kind::SimOpen) => {
            LOOSE_VOICES.to_string()
        }
        Kind::SimClose if innermost(&toks[..k]).is_some_and(|o| toks[o].kind == Kind::AngleOpen) => {
            if glued(&[Kind::Direction]) {
                r"The accent -> and the end of the chord read as >> here. Write a space between them: <c'' e''-> >4 with the duration after it.".to_string()
            } else {
                "This >> stands where a chord ends. Write one > and one duration after it: <c' e' g'>4 for example.".to_string()
            }
        }
        Kind::Reference => reference(t.name(), &defined),
        Kind::Scheme if x.starts_with('#') && glued(&[Kind::Note]) => {
            let signs = x.chars().take_while(|c| *c == '#').count();
            sharp_sign(&toks[k - 1].text, signs)
        }
        Kind::Scheme if x.starts_with('#') && glued(&[Kind::Octave, Kind::Duration, Kind::Dot]) => {
            late_sharp()
        }
        Kind::Scheme => hint("scheme").unwrap_or_default().to_string(),
        Kind::String if x.contains('\n') => ODD_QUOTE.to_string(),
        Kind::String | Kind::Markup => {
            r#"A text stands on its own in this bar. Write it on a note, above with ^ or below with _: c'4^"dolce"."#.to_string()
        }
        Kind::AngleClose => {
            "This > closes no chord. Write a chord in < > with one duration after it: <c' e' g'>4.".to_string()
        }
        _ if reason.starts_with("unattached post-event") => {
            let mark = match t.kind {
                Kind::Direction => None,
                _ => shown(x),
            };
            // `\\accent` has a short form, the only one a note takes.
            if let Some(sign) = abbreviation_for(t.name()).filter(|_| t.kind == Kind::Command) {
                return Told {
                    what,
                    text: format!("{x} has no note before it here. Write it as -{sign} right after the note it belongs to: c'4-{sign} d'4 for example."),
                    token: k,
                };
            }
            match mark {
                Some(m) => format!("{m} has no note before it here. Write it right after the note it belongs to: c'4{m}."),
                None => r#"A mark has no note before it here. Write it right after the note it belongs to: c'4-. or c'4^"dolce"."#.to_string(),
            }
        }
        _ if reason.contains("holds more than { } voices") => VOICES.to_string(),
        Kind::Command if matches!(t.name(), "new" | "context")
            && innermost(&toks[..k]).is_none_or(|o| toks[o].kind != Kind::SimOpen) =>
        {
            format!(r"{x} cannot stand in a bar. Remove it with its context name and its braces and write only the notes; two voices are << {{ … }} \\ {{ … }} >> in one bar.")
        }
        Kind::Command => command(t),
        _ => return stopped(shown(x), k),
    };
    Told {
        what,
        text,
        token: k,
    }
}

const VOICES: &str = r"The << >> of a bar holds only voices in braces. Write << { … } \\ { … } >> without \new Voice or \voiceOne, and notes struck together as a chord, <c' e'>4.";

const LOOSE_VOICES: &str = r"The voices of a bar stand in << >>, with braces around each voice. Write << { c''2 d''2 } \\ { a'1 } >> in the bar.";

/// A text whose quotes do not pair up on its line; either of the two may be missing.
pub(crate) const ODD_QUOTE: &str =
    "The quotes on this line do not pair up. Write every text between two \" on one line.";

pub(crate) const ESCAPED_QUOTE: &str = r#"A backslash stands before a quote here. Write the text with plain quotes, c'4^"dolce" for example; errors on other lines may come from it."#;

/// Whether the group that opens at or before token `k` is followed by `\\`.
fn loose_voices(toks: &[Token], k: usize) -> bool {
    let Some(open) = (0..=k.min(toks.len().saturating_sub(1)))
        .rev()
        .take(3)
        .find(|&j| toks[j].kind == Kind::BraceOpen)
    else {
        return false;
    };
    let mut depth = 0usize;
    for (j, t) in toks.iter().enumerate().skip(open) {
        match t.kind {
            Kind::BraceOpen => depth += 1,
            Kind::BraceClose if depth == 1 => {
                return toks
                    .get(j + 1)
                    .is_some_and(|n| n.kind == Kind::VoiceSeparator)
            }
            Kind::BraceClose => depth -= 1,
            _ => {}
        }
    }
    false
}

/// A dynamic or a mark written as a bare word (`mf`, `^mf`, `-staccato`).
fn mark_word(x: &str) -> Option<String> {
    if let Some(name) = V1_DYNAMICS.iter().find(|n| **n == x) {
        return Some(format!(
            r"{name} is a dynamic and needs a backslash. Write it right after the note: c'4\{name} d'4 for example."
        ));
    }
    let known = V1_ARTICULATIONS.iter().chain(V1_POST_COMMANDS);
    let name = known.copied().find(|n| *n == x)?;
    let form = match abbreviation_for(name) {
        Some(sign) => format!("-{sign}"),
        None => format!(r"\{name}"),
    };
    Some(format!(
        "{name} is a mark on a note. Write it right after the note: c'4{form} d'4 for example."
    ))
}

/// The place where the reading stopped, for a token without a message of its own.
fn stopped(at: Option<&str>, k: usize) -> Told {
    let forms = hint("L3.text_only")
        .and_then(|h| h.split_once(". "))
        .map_or("", |(_, forms)| forms);
    Told {
        what: at.and_then(token).map(str::to_string),
        text: match at {
            Some(x) => format!("Reading this bar stops at {}. {forms}", quoted(x)),
            None => hint("L3.text_only").unwrap_or_default().to_string(),
        },
        token: k,
    }
}

/// [`mark_word`] in a drum bar.
pub(crate) fn drum_mark(x: &str) -> Option<String> {
    Some(mark_word(x)?.replace("c'4", "bd4").replace("d'4", "sn4"))
}

pub(crate) const DRUM_KEY: &str =
    r"\key stands in a drum bar. Remove it with its note and mode; a drum staff has no key.";

fn drum_word(what: Option<String>, k: usize) -> Told {
    let mark = what.as_deref().and_then(drum_mark);
    let text = mark.unwrap_or_else(|| {
        hint("drummode")
            .unwrap_or_default()
            .replace("{what}", what.as_deref().unwrap_or("This"))
    });
    Told {
        what,
        text,
        token: k,
    }
}

/// A word that is no note name.
fn word(toks: &[Token], k: usize) -> String {
    let x = toks[k].text.as_str();
    let next = toks.get(k + 1).filter(|t| !t.space);
    // `F#`: the lexer ends the word before the sign.
    let signs = next
        .filter(|t| t.kind == Kind::Scheme)
        .map_or(0, |t| t.text.chars().take_while(|c| *c == '#').count());
    let written = format!("{x}{}", "#".repeat(signs));
    if x == "rest" || x == "Rest" {
        return "rest is not a note name. Write a rest as r with its duration: r4 is a quarter rest.".to_string();
    }
    let plain = x.trim_end_matches(['’', '‘', '′', '”', '″']);
    if plain.len() < x.len() && NoteNames::English.pitch(plain).is_some() {
        let one = |c| if matches!(c, '”' | '″') { 2 } else { 1 };
        let marks: usize = x[plain.len()..].chars().map(one).sum();
        let marks = "'".repeat(marks.min(5));
        return format!("The octave marks after {plain} are typographic signs. Write them with the plain apostrophe of the keyboard: {plain}{marks}4 for example.");
    }
    // Both readings are likely: a capital english name, or the german A flat and E flat.
    if let Some(step) = match x {
        "As" => Some("a"),
        "Es" => Some("e"),
        _ => None,
    } {
        return format!("{x} is not a note name. Write {step}s for {0} sharp or {step}f for {0} flat, in small letters.", step.to_uppercase());
    }
    let Some(name) = english_name(&written) else {
        if let Some(text) = mark_word(x) {
            return text;
        }
        if ariolos_engrave::drum_names().contains(&x) {
            return format!(
                r"{x} is a drum name, and this bar is not a drum bar. Write a drum bar as dr.1 = \drummode {{ bd4 sn4 bd4 sn4 }} and show its assembly on a \new DrumStaff."
            );
        }
        let subject = shown(x).unwrap_or("This word");
        return format!("{subject} is not a note name. Write english note names, c d e f g a b with s for sharp and f for flat (cs, bf), then the octave marks and the duration: cs''4.");
    };
    let subject = match written.as_str() {
        w if w.is_ascii() => w,
        _ => "This",
    };
    if x.starts_with(|c: char| c.is_ascii_uppercase()) {
        format!("{subject} is not a note name. Write {name} in small letters, then the octave as ' or , marks and the duration as a number: {name}'4 is a quarter note in the octave of middle C.")
    } else {
        format!("{subject} is not an english note name. Write {name}.")
    }
}

/// A backslash word the notation does not know.
pub(crate) fn reference(name: &str, defined: &impl Fn(&str) -> bool) -> String {
    if name.starts_with('"') {
        return ESCAPED_QUOTE.to_string();
    }
    let Some(shown) = identifier(name) else {
        return "A bar holds no variables. Write the notes themselves in the bar.".to_string();
    };
    if name.contains('.') {
        return format!(
            r"\{shown} stands inside a bar. Write the notes themselves here; only an assembly references bars."
        );
    }
    if defined(name) {
        return format!(
            r"\{shown} is a variable, and a bar holds none. Write its notes in the bar."
        );
    }
    let meant = match name {
        "r" => Some("r4 is a quarter rest"),
        "R" => Some("R1 is a rest of a whole bar of 4/4"),
        "s" => Some("s4 is a quarter spacer"),
        "a" | "b" | "c" | "d" | "e" | "g" => Some("c'4 is a quarter note"),
        _ => None,
    };
    if let Some(meant) = meant {
        return format!(r"\{shown} is not a command. Write it without the backslash: {meant}.");
    }
    let close = close_commands(name);
    if close.is_empty() {
        format!(
            r"\{shown} is not a command of Ariolos notation. Remove it, or write what it stands for with the marks and notes of the notation."
        )
    } else {
        format!(
            r"\{shown} is not a command of Ariolos notation. Write {} if you meant that, or remove it.",
            either(&close)
        )
    }
}

/// A command that does not stand in a bar.
fn command(t: &Token) -> String {
    let x = t.text.as_str();
    match t.name() {
        "relative" | "fixed" | "absolute" | "octaveCheck" => {
            format!(r"{x} is not allowed. Write every pitch with its own octave marks: c' is middle C, c'' the C above it, c the C below it.")
        }
        "new" | "context" => VOICES.to_string(),
        "repeat" => r"Only \repeat tremolo stands inside a bar. Write other repeated notes out; whole bars repeat with \repeat volta in the assembly.".to_string(),
        "chordmode" | "chords" => {
            format!(r#"{x} is not allowed in a bar. Write the notes of the chord, <c' e' g'>4, and a chord symbol as text on a note: c'4^"Cmaj7"."#)
        }
        "drums" => r"\drums is not allowed in a bar. Write a drum bar as \drummode { bd4 sn4 }.".to_string(),
        "drummode" | "notemode" | "figuremode" | "figures" => format!("{x} stands inside a bar. {}", hint_of("bar:mode")),
        "lyricmode" | "lyrics" | "lyricsto" | "addlyrics" => format!("{x} stands inside a bar. {}", hint_of("lyrics:inline")),
        "transpose" | "resetRelativeOctave" => {
            format!("{x} is not allowed. Write the notes out as they sound.")
        }
        _ => {
            let second = fix(x).unwrap_or_else(|| "Remove it and write plain notes, chords and rests.".to_string());
            format!("{x} cannot stand in a bar of Ariolos notation. {second}")
        }
    }
}

fn hint_of(key: &str) -> &'static str {
    crate::report::FIX_KEYS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, text)| text)
}

/// The parser's reasons for a construct that lacks a part, each with the whole form.
fn incomplete(reason: &str) -> Option<&'static str> {
    Some(match reason {
        r"\tuplet without a fraction" | r"\times without a fraction" | "tuplet without { }" => {
            r"A tuplet needs its ratio and braces. Write \tuplet 3/2 { c'8 d'8 e'8 } for three notes in the time of two."
        }
        r"\clef without a clef name" => {
            r"\clef needs a clef name. Write \clef treble or \clef bass."
        }
        r"\ottava without a number" => {
            r"\ottava needs a number with #. Write \ottava #1 for 8va and \ottava #0 to end it."
        }
        r"\skip without a duration" => r"\skip needs a duration. Write a spacer as s4.",
        r"\partial without a duration" => {
            r"\partial needs a duration. Write \partial 4 in the assembly head, not in a bar."
        }
        r"\key without a tonic" | r"\key without a mode" => {
            r"\key needs a note and a mode. Write \key g \major in the assembly, not in a bar."
        }
        r"unsupported \time form" => {
            r"\time needs a fraction. Write \time 3/4 in the assembly, not in a bar."
        }
        r"\tempo without '='" | r"\tempo without a number" | r"empty \tempo" => {
            r#"\tempo needs a text or a beat with its number. Write \tempo "Andante" 4 = 72."#
        }
        r"\bar without a bar-line string" => {
            r#"\bar needs a string. Write \bar "||" in the assembly after the bar reference."#
        }
        "empty chord <>" => {
            "This chord holds no notes. Write its notes in < >, or a rest such as r4."
        }
        "q without a preceding chord in the same bar" => {
            "q repeats a chord, and none stands before it. Write the chord itself: <c' e' g'>4."
        }
        "duration without a pitch" => {
            "A duration stands without a note. Write the note name before it: c'4."
        }
        "expected a note" => r"Grace notes stand in braces. Write \grace { c''16 d''16 }.",
        "nested { } inside a bar" => {
            r"Braces stand inside the bar's own braces. Remove the inner { }; only \tuplet, \grace and the voices of << { … } \\ { … } >> take braces."
        }
        "bar value is not a { } block" => {
            "The music of a bar stands in braces. Write mel.1 = { c'4 d'4 e'4 f'4 }."
        }
        r"\repeat tremolo without a count" | r"\repeat tremolo without { }" => {
            r"\repeat tremolo needs a count and braces. Write \repeat tremolo 4 { c'16 e'16 }."
        }
        _ => return None,
    })
}

/// The message of a level-1 finding, for the spellings that have one certain fix.
pub(crate) fn finding(
    toks: &[Token],
    k: usize,
    rule: &str,
    detail: &str,
    streams: &[String],
) -> Option<String> {
    match rule {
        "L1.duration" => {
            // The token read last: the pitch, its octave marks or the end of a chord.
            let mut from = k;
            while from > 0 && matches!(toks.get(from)?.kind, Kind::Octave | Kind::Accidental) {
                from -= 1;
            }
            let head: String = toks.get(from..=k)?.iter().map(|t| t.text.as_str()).collect();
            let chord = toks[from].kind == Kind::AngleClose;
            if !chord && !matches!(toks[from].kind, Kind::Note | Kind::Rest) {
                return None;
            }
            if from > 0 && toks[from - 1].text == r"\key" {
                return no_mode(&head);
            }
            if let Some(j) = length_after_mark(toks, k) {
                return Some(after(&toks[j - 1]).to_string());
            }
            if head == "R" {
                return Some("R has no duration. Write the length of the whole bar right after it: R1 in 4/4, R2. in 3/4.".to_string());
            }
            let subject = if chord { "A chord" } else { token(&head)? };
            Some(match running_length(toks, from) {
                Some(n) if chord => format!("{subject} has no duration. Write the one it repeats, {n}, right after its > and do the same for every note, rest and chord."),
                Some(n) => format!("{subject} has no duration. Write the one it repeats, {head}{n}, and do the same for every note, rest and chord."),
                None if chord => format!("{subject} has no duration. Write its length right after the >: <c' e' g'>4 is a quarter, <c' e' g'>8 an eighth."),
                None => format!("{subject} has no duration. Write its length right after it: {head}4 is a quarter, {head}8 an eighth."),
            })
        }
        "L1.syntax" if detail.starts_with(r"\times ") => Some(
            r"\times is not allowed. Write \tuplet with the ratio turned round: \tuplet 3/2 { … } instead of \times 2/3 { … }."
                .to_string(),
        ),
        "L1.syntax" if detail.starts_with(r"\skip ") => {
            Some(r"\skip is not allowed. Write a spacer as s with its duration: s4.".to_string())
        }
        "L1.syntax" if detail == "duration without a pitch" => {
            let at = toks.get(k)?;
            if at.kind == Kind::Reference && toks.get(k + 1).is_some_and(|n| !n.space) {
                let digits = &toks[k + 1].text;
                return bad_name(&format!("{}{digits}", at.name()), streams);
            }
            // `d''\\f4`: the cursor stands behind the mark.
            let length = toks.get(k + 1).is_some_and(|n| !n.space && is_length(n));
            if length && (is_mark(at) || is_text(at)) {
                return Some(after(at).to_string());
            }
            let statement = (0..=k).rev().take_while(|&j| {
                matches!(
                    toks[j].kind,
                    Kind::Number
                        | Kind::Duration
                        | Kind::Equals
                        | Kind::Word
                        | Kind::Note
                        | Kind::String
                        | Kind::Dot
                        | Kind::Command
                )
            });
            let command = statement
                .map(|j| &toks[j])
                .find(|t| t.kind == Kind::Command)
                .and_then(|t| form(&t.text));
            Some(command.map_or_else(
                || "A duration stands without a note. Write the note again with every duration: c'4 c'4 and not c'4 4 for example.".to_string(),
                str::to_string,
            ))
        }
        "L1.syntax" => {
            if let Some(word) = detail.strip_prefix("note name spelled ") {
                let (step, alter) = NoteNames::English.pitch(word)?;
                let name = pitch_name(step, Alter::from_halves(alter)?);
                return Some(format!("{} is not allowed as a note name. Write {name}.", token(word)?));
            }
            let (long, short) = detail.split_once(" instead of ")?;
            let long = token(long)?;
            let short = token(short).or_else(|| {
                (short.len() == 2 && short.is_ascii() && short.starts_with('-')).then_some(short)
            })?;
            Some(format!("{long} has a shorter form. Write c'4{short} d'4 with the mark right after the note."))
        }
        _ => None,
    }
}

const AFTER_MARK: &str = r"A duration stands after a mark here. Write it right after the note, and the mark after it: c'4\p and not c'\p4 for example.";

const AFTER_TEXT: &str = r#"A duration stands after a text here. Write it right after the note, and the text after it: c'4^"dolce" and not c'^"dolce"4 for example."#;

/// The message for a length after the mark or text `t`.
fn after(t: &Token) -> &'static str {
    if is_text(t) {
        AFTER_TEXT
    } else {
        AFTER_MARK
    }
}

fn is_text(t: &Token) -> bool {
    matches!(t.kind, Kind::String | Kind::Markup)
}

fn is_length(t: &Token) -> bool {
    matches!(t.kind, Kind::Number | Kind::Duration)
}

/// A dynamic, a script, a slur, a tie or a beam sign.
fn is_mark(t: &Token) -> bool {
    matches!(
        t.kind,
        Kind::Command | Kind::Script | Kind::Slur | Kind::Tie | Kind::Bracket
    )
}

/// The length glued to a mark after the note that ends at token `k` (`d''\f4`).
fn length_after_mark(toks: &[Token], k: usize) -> Option<usize> {
    let mut j = k + 1;
    while toks
        .get(j)
        .is_some_and(|t| !t.space && (is_mark(t) || is_text(t) || t.kind == Kind::Direction))
    {
        j += 1;
    }
    let length = toks.get(j).filter(|t| !t.space && is_length(t))?;
    // `c'-4` is a fingering.
    (length.start > 0 && (is_mark(&toks[j - 1]) || is_text(&toks[j - 1]))).then_some(j)
}

/// The length written last before token `k` in the same bar, with its dots.
fn running_length(toks: &[Token], k: usize) -> Option<String> {
    let j = (0..k)
        .rev()
        .take_while(|&j| toks[j].kind != Kind::Equals)
        .find(|&j| toks[j].kind == Kind::Duration)?;
    let mut length = token(&toks[j].text)?.to_string();
    let dots = toks[j + 1..]
        .iter()
        .take_while(|t| t.kind == Kind::Dot && !t.space);
    length.extend(dots.map(|_| '.'));
    Some(length)
}

/// The complete form of a command of the assembly head that cannot be read as written.
pub(crate) fn form(word: &str) -> Option<&'static str> {
    Some(match word {
        r"\tempo" => {
            r#"This \tempo cannot be read. Write \tempo 4 = 90, \tempo "Allegro" or \tempo "Allegro" 4 = 90, with the text in quotes and a whole number."#
        }
        r"\time" => {
            r"This \time cannot be read. Write the meter as a fraction: \time 4/4 for common time, \time 2/2 for cut time."
        }
        r"\bar" => {
            r#"This \bar cannot be read. Write its sign in quotes: \bar "|." or \bar "||" for example."#
        }
        r"\partial" => {
            r"This \partial cannot be read. Write it with one duration: \partial 4 for a quarter note."
        }
        r"\mark" => {
            r#"This \mark cannot be read. Write a rehearsal mark as \mark \default and a section name as \sectionLabel "Chorus"."#
        }
        r"\sectionLabel" => {
            r#"This \sectionLabel cannot be read. Write its text in quotes: \sectionLabel "Chorus"."#
        }
        r"\clef" => r"This \clef has no name. Write \clef treble or \clef bass for example.",
        _ => return None,
    })
}

/// A `\key` whose tonic has no `\major` or `\minor` after it.
pub(crate) fn no_mode(tonic: &str) -> Option<String> {
    let tonic = token(tonic)?;
    Some(format!(
        r"\key {tonic} has no mode. Write \key {tonic} \major or \key {tonic} \minor with the backslash."
    ))
}

/// The tonic of the first `\key` of `toks` that has a tonic and no mode.
pub(crate) fn key_without_mode(toks: &[Token]) -> Option<&Token> {
    toks.windows(3).find_map(|w| {
        let mode = w[2].kind == Kind::Command && V1_MODES.contains(&w[2].name())
            || w[2].kind == Kind::Reference;
        (w[0].text == r"\key" && w[1].kind == Kind::Note && !mode).then_some(&w[1])
    })
}

/// `mel1`, `mel_1` or `mel-1` as bar 1 of `mel`, for a stream the score has.
pub(crate) fn stream_bar<'n>(name: &'n str, streams: &[String]) -> Option<(&'n str, &'n str)> {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = &name[stem.len()..];
    let stream = stem.strip_suffix(['_', '-']).unwrap_or(stem);
    (!number.is_empty() && streams.iter().any(|s| s == stream)).then_some((stream, number))
}

/// A name with a digit, `_` or `-` (`violin1`, `mel_one`), without the label of a bar.
pub(crate) fn bad_name(name: &str, streams: &[String]) -> Option<String> {
    let shown = Some(name).filter(|n| {
        n.len() <= 40 && n.starts_with(|c: char| c.is_ascii_alphabetic()) && {
            let sign = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
            n.chars().all(sign)
        }
    })?;
    let lead = format!("{shown} cannot be a name, because a name holds letters only.");
    if let Some((stream, number)) = stream_bar(shown, streams) {
        return Some(format!("{lead} Write bar {number} of {stream} as {stream}.{number}, with a dot, and any other name with letters."));
    }
    Some(format!(
        r"{lead} Write it with letters everywhere, in the bars, the assembly and \score: violinOne for violin1 for example."
    ))
}

// ---- lengths -----------------------------------------------------------------------------------------

/// Where the length a bar must have comes from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Source<'t> {
    Partial,
    /// The meter as written: numerator and denominator.
    Time(&'t (i128, i128)),
}

/// What the notes of a bar say besides its length.
#[derive(Debug, Clone, Default)]
pub(crate) struct Counted {
    /// The length of each voice of a bar that is one `<< { } \\ { } >>`.
    pub voices: Vec<Frac>,
    pub tuplet: bool,
    /// The ratio of a `\tuplet 2/3` that makes the bar exact when turned round.
    pub turned: Option<[u32; 2]>,
}

/// A bar that lasts `actual` where its meter or pickup gives `expected`.
pub(crate) fn length(
    actual: Frac,
    expected: Frac,
    source: Source<'_>,
    counted: &Counted,
) -> Option<String> {
    let voices = &counted.voices;
    let long = actual > expected;
    let (more, less) = if long {
        (actual, expected)
    } else {
        (expected, actual)
    };
    let off = more.checked_add(Frac::new(-less.num(), less.den())?)?;
    // Both over one denominator, that of the meter at least: 9/8 against 8/8, not against 1.
    let least = match source {
        Source::Partial => 4,
        Source::Time((_, den)) => *den,
    };
    let over = lcm(lcm(actual.den(), expected.den())?, least)?;
    let part = |f: Frac| {
        let count = f.num().checked_mul(over / f.den())?;
        Some(format!("{count}/{over}"))
    };
    let gives = match source {
        Source::Partial => format!(r"its \partial gives {}", part(expected)?),
        Source::Time((num, den)) if *den == over => format!(r"its \time is {num}/{den}"),
        Source::Time((num, den)) => format!(r"its \time {num}/{den} holds {}", part(expected)?),
    };
    let way = if long { "long" } else { "short" };
    let subject = match voices.iter().filter(|v| **v == actual).count() {
        1 if long && voices.len() > 1 => {
            format!(
                "Voice {} of the bar",
                voices.iter().position(|v| *v == actual)? + 1
            )
        }
        _ => "The bar".to_string(),
    };
    let first = if actual.is_zero() {
        format!("The bar is empty, but {gives}.")
    } else {
        format!(
            "{subject} is {} too {way}: it lasts {} and {gives}.",
            note_length(off),
            part(actual)?
        )
    };
    let second = if let Some([a, b]) = counted.turned {
        return Some(format!(
            r"{first} Write the ratio of \tuplet {a}/{b} the other way round: \tuplet {b}/{a} {{ … }}."
        ));
    } else if counted.tuplet && off.den() & (off.den() - 1) != 0 {
        r"Check the tuplets: \tuplet 3/2 { … } holds three equal notes, or notes that add up to them."
    } else if long {
        "Shorten or remove notes until the durations add up to exactly one bar."
    } else {
        "Write the missing notes or rests until the durations add up to exactly one bar."
    };
    Some(format!("{first} {second}"))
}

/// The length of a bar whose durations are not all written or readable.
/// Voice `voice` of a `<< { } \\ { } >>` lasts `lasts`, the longest one `longest`.
pub(crate) fn short_voice(voice: usize, lasts: Frac, longest: Frac) -> Option<String> {
    let off = longest.checked_add(Frac::new(-lasts.num(), lasts.den())?)?;
    let over = lcm(lcm(lasts.den(), longest.den())?, 4)?;
    let part = |f: Frac| Some(format!("{}/{over}", f.num().checked_mul(over / f.den())?));
    let first = if lasts.is_zero() {
        format!("Voice {voice} of this bar is empty.")
    } else {
        format!(
            "Voice {voice} of this bar is {} shorter than the longest one: it lasts {} and not {}.",
            note_length(off),
            part(lasts)?,
            part(longest)?
        )
    };
    // The silence in plain spacers, the longest first.
    let mut spacers = Vec::new();
    let mut left = off;
    for den in [1, 2, 4, 8, 16, 32, 64, 128] {
        let value = Frac::new(1, den)?;
        while left >= value && spacers.len() < 8 {
            spacers.push(format!("s{den}"));
            left = left.checked_add(Frac::new(-1, den)?)?;
        }
    }
    let second = if left.is_zero() {
        format!(
            "Write its missing notes or rests, or {} if it is silent there.",
            spacers.join(" ")
        )
    } else {
        r"Check its tuplets: \tuplet 3/2 { … } holds three equal notes, or notes that add up to them."
            .to_string()
    };
    Some(format!("{first} {second}"))
}

pub(crate) const LENGTH_UNSURE: &str = "The length of this bar is not certain while a duration in it is missing or cannot be read. Correct the other errors of this bar first, then check again.";

/// A bar that ends on the other staff.
pub(crate) fn staff_return(own: &str, other: &str) -> String {
    format!(
        r#"This bar ends on the staff "{other}", and the next bar would start there. Write \change Staff = "{own}" as the last item of the bar; a bar that goes on there begins with \change Staff = "{other}"."#
    )
}

/// A `\change Staff` to a staff that is not one of the two of the part.
pub(crate) fn staff_name(written: &str, own: &str, other: &str) -> String {
    format!(
        r#""{written}" is not a staff of this part. Write \change Staff = "{other}" to leave the stream's own staff and \change Staff = "{own}" to come back."#
    )
}

/// A bar whose assembly `name` gives no `\time` before it; `other`: an assembly with its meter.
pub(crate) fn no_time(name: &str, other: Option<(&str, (i128, i128))>) -> Option<String> {
    let name = identifier(name)?;
    let has = other
        .and_then(|(n, (num, den))| Some(format!(r"; {} has \time {num}/{den}", identifier(n)?)))
        .unwrap_or_default();
    Some(format!(
        r"This bar cannot be measured, because {name} gives no \time before it. Write \time in the head of {name} and leave the notes as they are{has}."
    ))
}

pub(crate) const BAD_TIME: &str = r"This bar cannot be measured, because its \time is not possible. Correct the \time in the assembly first.";

/// A bar 0 of length `actual` whose assembly has no `\partial`.
pub(crate) fn no_partial(actual: Frac) -> String {
    let (n, d) = (actual.num(), actual.den());
    let value = match n {
        1 => format!("{d}"),
        3 if d > 1 => format!("{}.", d / 2),
        _ => format!("{d}*{n}"),
    };
    format!(
        r"Bar 0 is a pickup, but its assembly gives no pickup length. Write \partial {value} as the last item of the head of every assembly, before the reference to bar 0."
    )
}

/// A bar 1 that a `\partial` makes a pickup of length `expected`, in a score without bar 0.
pub(crate) fn no_bar_zero(stream: &str, expected: Frac) -> Option<String> {
    let stream = identifier(stream)?;
    Some(format!(
        r"\partial makes this bar a pickup of {}/{}, and it lasts longer. Write the pickup as a bar of its own, {stream}.0 = {{ … }}, in every stream and reference it first, or remove \partial from every assembly.",
        expected.num(),
        expected.den()
    ))
}

/// A bar variable that holds `count` whole bars with `|` between them.
pub(crate) fn several_bars(count: usize) -> String {
    format!("This variable holds {count} bars. Write each bar in a variable of its own and number the following bars on in every stream.")
}

fn lcm(a: i128, b: i128) -> Option<i128> {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    (a / x).checked_mul(b)
}

/// `an eighth note`, `a dotted quarter note`, else the fraction of a whole note.
fn note_length(f: Frac) -> String {
    const NAMES: &[(i128, &str)] = &[
        (1, "whole"),
        (2, "half"),
        (4, "quarter"),
        (8, "eighth"),
        (16, "16th"),
        (32, "32nd"),
        (64, "64th"),
    ];
    let name = |den: i128| NAMES.iter().find(|(d, _)| *d == den).map(|(_, n)| *n);
    match (f.num(), f.den()) {
        (1, den) => match name(den) {
            Some("eighth") => return "an eighth note".to_string(),
            Some(n) => return format!("a {n} note"),
            None => {}
        },
        (3, den) if den > 1 => {
            if let Some(n) = name(den / 2) {
                return format!("a dotted {n} note");
            }
        }
        _ => {}
    }
    format!("{}/{} of a whole note", f.num(), f.den())
}

// ---- assemblies --------------------------------------------------------------------------------------

/// The item at token `i`, at top level, that is no definition: a stray closing sign, a name
/// that cannot be one, a definition without its `=`, or text. With the name it was to define.
pub(crate) fn top_level(
    toks: &[Token],
    i: usize,
    streams: &[String],
) -> Option<(String, Option<String>)> {
    let mut defines = None;
    let text = top_level_text(toks, i, streams, &mut defines)?;
    Some((text, defines))
}

fn top_level_text(
    toks: &[Token],
    i: usize,
    streams: &[String],
    defines: &mut Option<String>,
) -> Option<String> {
    let t = &toks[i];
    if closes(t) {
        return Some(format!(
            "This {} closes nothing. Remove it, or write its opening sign before it; errors on the lines after it may come from it.",
            t.text
        ));
    }
    if let Some(j) = unseen(toks, i, i) {
        return (j == i).then(|| UNSEEN.to_string());
    }
    let small = t.name().to_ascii_lowercase();
    if t.text.starts_with('\\')
        && t.name() != small
        && matches!(small.as_str(), "score" | "header" | "version" | "language")
    {
        return Some(format!(
            r"This command stands in small letters. Write \{small} here."
        ));
    }
    if !matches!(t.kind, Kind::Word | Kind::Note | Kind::Rest | Kind::Other) {
        return None;
    }
    // The line up to its `=` or `{`.
    let line = &toks[i..];
    let end = line
        .iter()
        .enumerate()
        .position(|(j, t)| j > 0 && (t.nl || matches!(t.kind, Kind::Equals | Kind::BraceOpen)));
    let head = &line[..end.unwrap_or(1)];
    let sign = end.map(|e| &line[e]).filter(|t| !t.nl).map(|t| t.kind);
    let written: String = head.iter().map(|t| t.text.as_str()).collect();
    let glued = head[1..].iter().all(|t| !t.space);
    let written = written.trim_end_matches(':');
    let (name, label) = match written.split_once('.') {
        Some((n, l)) => (n, Some(l)),
        None => (written, None),
    };
    let letters = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_alphabetic());
    let number = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let bar = label.is_none_or(number);
    match sign {
        // `mel1` in a score with bars of `mel`: a bar without its dot, more likely than a name.
        Some(Kind::Equals) if glued && name.bytes().any(|b| b.is_ascii_digit()) => {
            if let (Some((stream, number)), None) = (stream_bar(name, streams), label) {
                *defines = Some(format!("{stream}.{number}"));
            }
            bad_name(name, streams)
        }
        Some(Kind::Equals) if letters(name) && label.is_some_and(number) => {
            *defines = Some(written.to_string());
            Some(format!("A space stands in this name. Write {written} = {{ … }} without it."))
        }
        Some(Kind::BraceOpen) if matches!(written, "score" | "header") => {
            Some(format!(r"{written} is a command here. Write \{written} {{ … }} with its backslash."))
        }
        Some(Kind::BraceOpen) if letters(name) && bar && glued => {
            *defines = Some(written.to_string());
            Some(format!("{written} has no = before its {{. Write {written} = {{ … }}."))
        }
        _ if t.kind == Kind::Word || t.kind == Kind::Other => Some("This text is no part of the score. Remove everything outside the variables and \\score, or write a remark as a % comment.".to_string()),
        _ => None,
    }
}

/// The value of `name` ends with a `}` on `line`, and further on a `}` is left over.
pub(crate) fn early_close(name: &str, line: u32, assembly: bool) -> Option<String> {
    let place = if assembly {
        r", which stands after \repeat volta 2 and around each ending of \alternative"
    } else {
        ""
    };
    Some(format!(
        "The braces of {} do not pair: a }} on line {line} closes it too early. Remove that }}, or write the missing {{ before it{place}.",
        identifier(name)?
    ))
}

/// A `}` on a line of its own is left over behind the value of `name`, which begins on `line`.
pub(crate) fn one_too_many(name: &str, line: u32) -> Option<String> {
    Some(format!(
        "The braces of {} do not pair: it has one }} more than {{, and this }} is left over. Find the }} too many or the missing {{ from line {line} on, and leave this one if it ends the variable.",
        identifier(name)?
    ))
}

/// `labels` as `bar 2`, `bars 2, 3 and 5` or, for more than five, `bars 2, 3, 4, 5, 6 and more`.
fn bars(labels: &[&str]) -> String {
    let known: Vec<&str> = labels.iter().filter_map(|l| identifier(l)).collect();
    match known.as_slice() {
        [] => "a bar".to_string(),
        [one] => format!("bar {one}"),
        [init @ .., last] if known.len() <= 5 => format!("bars {} and {last}", init.join(", ")),
        many => format!("bars {} and more", many[..5].join(", ")),
    }
}

/// The assembly `name` of `stream` leaves out the bars `missing`, which the score has.
pub(crate) fn left_out(name: &str, stream: &str, missing: &[&str]) -> Option<String> {
    let first = identifier(missing.first()?)?;
    let (name, stream) = (identifier(name)?, identifier(stream)?);
    Some(format!(
        r"{name} leaves out {}. Reference every bar of the score once, in order, each followed by |: \{stream}.{first} |.",
        bars(missing)
    ))
}

/// `\stream.label` in an assembly, whose stream has no bars; `streams` are the streams the
/// score has.
pub(crate) fn no_stream(stream: &str, label: &str, streams: &[String]) -> Option<String> {
    let (stream, label) = (identifier(stream)?, identifier(label)?);
    let near = nearest(stream, streams.iter().map(String::as_str));
    let meant: Vec<String> = near.iter().map(|n| format!(r"\{n}.{label}")).collect();
    let second = if meant.is_empty() {
        "Reference only bars that exist, all of one stream.".to_string()
    } else {
        format!("Write {} if you meant that.", either(&meant))
    };
    Some(format!(
        r"\{stream}.{label} names no bar, because no bar of {stream} is defined. {second}"
    ))
}

/// The assembly `name` has no `missing` in its head; `time` is the meter of another assembly.
pub(crate) fn no_head(name: &str, missing: &[&str], time: Option<(i128, i128)>) -> Option<String> {
    let all = match missing {
        [init @ .., last] if !init.is_empty() => format!("{} and {last}", init.join(", ")),
        one => one.first()?.to_string(),
    };
    let order = match time {
        Some((num, den)) => format!(r"in this order: \clef treble \key c \major \time {num}/{den}"),
        None if missing.contains(&r"\time") => {
            r"with \clef, \key and \time in this order, the \time with the meter of the piece"
                .to_string()
        }
        None => r"with \clef, \key and \time in this order".to_string(),
    };
    Some(format!(
        r"{} does not give {all} before its first bar. Begin every assembly {order}.",
        identifier(name)?
    ))
}

/// `word` stands in the head of the assembly `name` and cannot be read.
pub(crate) fn head_unread(name: &str, word: &str) -> Option<String> {
    Some(format!(
        "The {} in the head of {} cannot be read. Correct it there, as its other error says, and write no second one.",
        token(word)?,
        identifier(name)?
    ))
}

/// The assembly `name` holds drum bars and stands on a pitched staff or on none.
pub(crate) fn drums_on_staff(name: &str) -> Option<String> {
    let name = identifier(name)?;
    Some(format!(
        r"{name} holds drum bars, so it stands on a \new DrumStaff. Write \new DrumStaff \{name} in \score; its head needs \time, but no \clef and no \key."
    ))
}

/// `\global` in the assembly `name`.
pub(crate) fn variable_in_assembly(variable: &str, name: &str) -> Option<String> {
    let (variable, name) = (identifier(variable)?, identifier(name)?);
    Some(format!(
        r"\{variable} is a variable, and an assembly holds none. Write its commands out in {name}, for example \clef treble \key g \major \time 3/4."
    ))
}

/// An `\alternative` whose endings have no braces of their own.
/// `endings` are their bar references as written, `mel.2`.
pub(crate) fn endings(endings: &[Vec<String>]) -> String {
    let known = endings.iter().flatten().all(|r| identifier(r).is_some());
    let count: usize = endings.iter().map(Vec::len).sum();
    let example = if known && (1..=6).contains(&count) {
        let one = |refs: &Vec<String>| {
            let bars: String = refs.iter().map(|r| format!(r"\{r} | ")).collect();
            format!("{{ {bars}}}")
        };
        let all: Vec<String> = endings.iter().map(one).collect();
        all.join(" ")
    } else {
        r"{ \upper.3 | } { \upper.4 | }".to_string()
    };
    format!(
        r"Each ending needs braces of its own inside \alternative. Write \alternative {{ {example} }}, with all bars of one ending inside its braces."
    )
}

/// The repeats of two assemblies differ.
pub(crate) fn repeats_differ(name: &str, lead: &str) -> Option<String> {
    let (name, lead) = (identifier(name)?, identifier(lead)?);
    Some(format!(
        r"The repeats in {name} and {lead} differ. Write the same \repeat volta and \alternative around the same bars in every assembly."
    ))
}

/// `\clef`, `\voiceOne` … beside an assembly in `\score`.
pub(crate) fn in_score(word: &str, assembly: Option<&str>) -> Option<String> {
    let word = token(word)?;
    let assembly = assembly.and_then(identifier).unwrap_or("upper");
    Some(format!(
        r"{word} stands in \score, where a staff holds only its assembly: \new Staff \{assembly}. Move it to the head of that assembly, if it is not there yet."
    ))
}

/// The reference `\stream.label` has no bar check after it.
pub(crate) fn no_check(stream: &str, label: &str) -> Option<String> {
    let (stream, label) = (identifier(stream)?, identifier(label)?);
    Some(format!(
        r"\{stream}.{label} has no | after it. Write \{stream}.{label} | with every bar reference."
    ))
}

/// A change that only the first assembly writes; `has`: the first one has it at that place.
pub(crate) fn first_only(word: &str, name: &str, first: &str, has: bool) -> Option<String> {
    let (name, first) = (identifier(name)?, identifier(first)?);
    let way = if has {
        format!("{first} already has it there, so remove it from {name}")
    } else {
        format!("Move it to {first}")
    };
    Some(format!(
        "{word} stands in {name}, but only the first assembly gives tempo and marks. {way}."
    ))
}

/// `name` and `first` do not change meter, key or bar line at the same bars.
pub(crate) fn changes_differ(name: &str, first: &str) -> Option<String> {
    let (name, first) = (identifier(name)?, identifier(first)?);
    Some(format!(
        r"The \time, \key, \partial or \bar changes in {name} differ from those in {first}. Write the same ones at the same bars in every assembly."
    ))
}

/// `name` is defined and nothing shows it.
pub(crate) fn not_shown(name: &str, how: Unshown) -> Option<String> {
    let name = identifier(name)?;
    Some(match how {
        Unshown::Bar => format!(
            r"No assembly references {name}. Write \{name} | in its assembly, or remove the bar from every staff."
        ),
        Unshown::Assembly => format!(
            r"\score does not show {name}. Write \new Staff \{name} there, or remove {name}."
        ),
        Unshown::Drums => format!(
            r"\score does not show {name}. Write \new DrumStaff \{name} there, or remove {name}."
        ),
        Unshown::Stream => format!(
            r"The bars of {name} stand in no assembly. Write an assembly that references them, or remove them."
        ),
    })
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Unshown {
    Bar,
    Assembly,
    /// An assembly of drum bars.
    Drums,
    Stream,
}

/// A `midiInstrument` that is no exact General MIDI name.
pub(crate) fn instrument(written: &str) -> Option<String> {
    // Common names General MIDI does not have.
    const OTHER: &[(&str, &str)] = &[
        ("piano", "acoustic grand"),
        ("grand piano", "acoustic grand"),
        ("acoustic grand piano", "acoustic grand"),
        ("electric piano", "electric piano 1"),
        ("harp", "orchestral harp"),
        ("horn", "french horn"),
        ("violoncello", "cello"),
        ("double bass", "contrabass"),
        ("bass guitar", "electric bass (finger)"),
        ("electric bass", "electric bass (finger)"),
        ("bass", "acoustic bass"),
        ("guitar", "acoustic guitar (nylon)"),
        ("acoustic guitar", "acoustic guitar (nylon)"),
        ("electric guitar", "electric guitar (clean)"),
        ("organ", "church organ"),
        ("strings", "string ensemble 1"),
        ("choir", "choir aahs"),
        ("voice", "choir aahs"),
        ("saxophone", "alto sax"),
        ("alto saxophone", "alto sax"),
        ("tenor saxophone", "tenor sax"),
        ("soprano saxophone", "soprano sax"),
        ("baritone saxophone", "baritone sax"),
    ];
    let small = written.trim().to_lowercase();
    let known = |name: &str| ariolos_musicxml::gm_name(name);
    let name = OTHER
        .iter()
        .find(|(n, _)| *n == small)
        .and_then(|(_, gm)| known(gm))
        .or_else(|| known(&small))?;
    Some(format!("This midiInstrument is not an exact General MIDI name. Write midiInstrument = \"{name}\", or another General MIDI name in lowercase."))
}

/// `stream` has no bar `label`; `others` have it, the first of them on line `line`.
pub(crate) fn no_bar(
    stream: &str,
    label: &str,
    others: &[&str],
    line: Option<u32>,
) -> Option<String> {
    let (stream, label) = (identifier(stream)?, identifier(label)?);
    let other = identifier(others.first()?)?;
    let place = line.map_or(String::new(), |n| format!(" on line {n}"));
    let write = format!("Write {stream}.{label} = {{ … }} and reference it in the assembly");
    Some(if others.len() == 1 {
        format!("{stream} has no bar {label}; only {other} has one,{place}. {write}, or remove {other}.{label} and its reference.").replace(",.", ".")
    } else {
        format!("{stream} has no bar {label}, but {other} has one{place}. {write}.")
    })
}

/// `\verse` after a `\lyricsto`, defined nowhere.
pub(crate) fn no_verse(name: &str, close: &str) -> Option<String> {
    let name = identifier(name)?;
    let meant = if close.is_empty() {
        String::new()
    } else {
        format!("{close} if you meant that, or define ")
    };
    Some(format!(
        r"\{name} is referenced but never defined. Write {meant}{name} = \lyricmode {{ … }}."
    ))
}

/// `\name` stands in the score and is defined nowhere; `close` names what it may mean.
pub(crate) fn undefined(name: &str, close: &str) -> Option<String> {
    let name = identifier(name)?;
    let second = if close.is_empty() {
        format!("Write {name} = {{ … }} or remove the reference.")
    } else {
        format!("Write {close} if you meant that, or define {name} = {{ … }}.")
    };
    Some(format!(
        r"\{name} is referenced but never defined. {second}"
    ))
}

/// An assembly references `label` of `stream` again (`again`) or after a later bar.
pub(crate) fn out_of_order(stream: &str, label: &str, again: bool) -> Option<String> {
    let (stream, label) = (identifier(stream)?, identifier(label)?);
    Some(if again {
        format!(
            r"\{stream}.{label} is referenced twice. Give the repeated music a bar number of its own, or repeat the bars with \repeat volta 2 {{ … }}."
        )
    } else {
        format!(r"\{stream}.{label} stands after a later bar. Reference the bars in rising order.")
    })
}

/// The assembly `name` references bars of more than one stream: each stream with its number
/// of references and the first of them. `exists` says whether a bar is defined.
pub(crate) fn mixed(
    name: &str,
    streams: &[(&str, usize, &str)],
    exists: impl Fn(&str, &str) -> bool,
) -> Option<String> {
    let name = identifier(name)?;
    if let Some((main, _, _)) = streams.iter().find(|s| s.1 > 1) {
        if let [(stray, 1, label)] = streams
            .iter()
            .filter(|s| s.0 != *main)
            .collect::<Vec<_>>()
            .as_slice()
        {
            if exists(main, label) {
                let (main, stray, label) =
                    (identifier(main)?, identifier(stray)?, identifier(label)?);
                return Some(format!(
                    r"{name} references \{stray}.{label} among the bars of {main}. Write \{main}.{label} there."
                ));
            }
        }
    }
    let known: Option<Vec<&str>> = streams.iter().map(|s| identifier(s.0)).collect();
    let known = known?;
    let (last, init) = known.split_last()?;
    if init.is_empty() {
        return None;
    }
    Some(format!("{name} references bars of {} and {last}. Write one assembly for each stream, with the bars of that stream only.", init.join(", ")))
}

// ---- errors that follow from another -------------------------------------------------------------------

/// `name` on line `line` was not read because of the mistake on line `cause`.
pub(crate) fn unread(name: &str, line: u32, cause: u32) -> Option<String> {
    let name = identifier(name)?;
    let place = if line == cause {
        String::new()
    } else {
        format!(" on line {line}")
    };
    Some(format!("{name}{place} could not be read because of the mistake on line {cause}. Correct that first, then check again."))
}

/// An error that may be no more than the consequence of the mistake on line `cause`.
pub(crate) fn follows(cause: u32) -> String {
    format!("This may only follow from the mistake on line {cause}. Correct that first, then check again.")
}

/// A slur, a tie or a pedal that may only seem unpaired while `bar` cannot be read or measured.
pub(crate) fn pairs_unsure(bar: &str) -> Option<String> {
    let bar = identifier(bar)?;
    Some(format!("This may only follow from the mistake in {bar}. Correct {bar} first and check again before you change a slur, tie or pedal here."))
}

/// `\reference` inside the bar `name`.
pub(crate) fn bar_in_bar(name: &str, reference: &str) -> Option<String> {
    let (name, reference) = (identifier(name)?, identifier(reference)?);
    Some(format!(
        r"\{reference} stands inside the bar {name}. Write the notes themselves there; only an assembly references bars."
    ))
}

// ---- texts only the engraver refuses -------------------------------------------------------------------

/// Why the engraver cannot read a bar the checks accept, from the bar's tokens.
pub(crate) fn unreadable(bar: &[Token]) -> Option<String> {
    let code: Vec<&Token> = bar.iter().filter(|t| !t.kind.is_comment()).collect();
    let stray = code.windows(3).any(|w| {
        w[1].kind == Kind::VoiceSeparator
            && (w[0].kind != Kind::BraceClose || w[2].kind != Kind::BraceOpen)
    });
    if stray {
        return Some(r"A \\ stands here without a voice on both sides. Write one \\ between two voices and none at the ends: << { … } \\ { … } >> in the bar.".to_string());
    }
    code.iter().any(|t| t.text == r"\tweak").then(|| {
        r"\tweak is a setting Ariolos notation does not use. Remove it with its property and value, the layout is automatic.".to_string()
    })
}

/// Text beside a string in `\header`: a quote sign inside a title.
pub(crate) fn broken_title(header: &[Token]) -> Option<usize> {
    (1..header.len()).find(|&k| {
        let (before, t) = (&header[k - 1], &header[k]);
        !t.nl
            && !before.kind.is_comment()
            && !t.kind.is_comment()
            && (before.kind == Kind::String && !matches!(t.kind, Kind::BraceClose | Kind::Equals)
                || t.kind == Kind::String && !matches!(before.kind, Kind::Equals | Kind::BraceOpen))
            && header.get(k + 1).is_none_or(|n| n.kind != Kind::Equals)
    })
}

pub(crate) const TITLE_QUOTES: &str = r#"A header text holds a quote sign here. Write quotes inside it as \" or leave them out: "The \"Big\" One" for example."#;

pub(crate) const GROUP_BRACES: &str = r"The staves of \score and of a group stand in << >>, not in { }. Write \new PianoStaff << \new Staff \upper \new Staff \lower >>.";

/// What a drum bar holds that a drum bar does not take, from its tokens.
pub(crate) fn drum_bar(bar: &[Token]) -> Option<String> {
    let mut chord = false;
    for (k, t) in bar.iter().enumerate() {
        let x = t.text.as_str();
        let before = k.checked_sub(1).map(|j| &bar[j]);
        let after = |kinds: &[Kind]| before.is_some_and(|b| !t.space && kinds.contains(&b.kind));
        match t.kind {
            Kind::AngleOpen => chord = true,
            Kind::AngleClose => chord = false,
            Kind::Duration | Kind::Number if chord && after(&[Kind::Note]) => {
                return Some("A duration stands inside a chord. Write one duration after the closing sign: <bd hh>4 for example.".to_string());
            }
            Kind::Duration | Kind::Number
                if after(&[Kind::Note, Kind::Rest])
                    && !matches!(x, "1" | "2" | "4" | "8" | "16" | "32" | "64" | "128") =>
            {
                return Some(format!(
                    r"{} is not a duration. Write 1, 2, 4, 8, 16, 32, 64 or 128, with dots for longer notes and \tuplet 3/2 {{ … }} for triplets.",
                    token(x)?
                ));
            }
            Kind::Octave | Kind::Other if x.starts_with('\'') => {
                return Some(
                    "Drum names take no octave marks. Write bd4 and not bd'4 for example."
                        .to_string(),
                );
            }
            Kind::Comma | Kind::Octave if x.starts_with(',') => {
                return Some("A comma stands between notes. Separate notes with spaces only: bd4 sn4 for example.".to_string());
            }
            Kind::Word if after(&[Kind::Direction]) => {
                return Some(drum_mark(x).unwrap_or_else(|| r#"A word after -, ^ or _ needs quotes. Write a text on a note as bd4^"dolce" with the quotes."#.to_string()));
            }
            Kind::String if !after(&[Kind::Direction]) => {
                return Some(r#"A text stands on its own in this bar. Write it on a note, above with ^ or below with _: bd4^"dolce" for example."#.to_string());
            }
            _ => {}
        }
    }
    Some(r"This bar holds something Ariolos notation does not read. Write a drum bar with drum names and durations, rests, chords such as <bd hh>4 and marks on notes only.".to_string())
}

// ---- texts the parser refuses --------------------------------------------------------------------------

/// The issue of a text the parser refuses: its category with the line, the variable and what
/// to change there, as far as the tokens tell.
pub fn refusal(source: &str, refused: &Unsupported) -> Issue {
    let code = format!("unsupported:{}", refused.category().code());
    let toks = ariolos_lex::tokenize(source);
    let lines = LineIndex::new(source);
    let line = |t: &Token| lines.line(t.start);
    let mut issue = Issue::new(&code);
    let stop = refused
        .offset()
        .map(|at| toks.partition_point(|t| t.start < at));
    let at_stop = stop.and_then(|k| toks.get(k));
    if let Some(t) = at_stop {
        issue = issue.line(line(t));
    }
    if let Some((name, _)) = stop.and_then(|k| definition_before(&toks, k)) {
        issue = issue.at(&name);
    }
    let braces = matches!(
        refused.category(),
        Category::Unterminated | Category::Unbalanced | Category::NoLanguage | Category::Malformed
    );
    if let Some((n, k)) = odd_quote(&toks, &lines).filter(|_| braces) {
        let place =
            definition_before(&toks, k).and_then(|(name, _)| identifier(&name).map(str::to_string));
        issue = issue.line(n).detail(ODD_QUOTE.to_string());
        issue.at = place;
        return issue;
    }
    if matches!(
        refused.category(),
        Category::Unterminated | Category::Unbalanced
    ) {
        // The lexer reads what follows these words in a mode of its own.
        let own = |n: &str| matches!(n, "chords" | "chordmode" | "figures" | "figuremode");
        let named = definitions(&toks)
            .into_iter()
            .find(|(n, _)| own(n.split('.').next().unwrap_or(n)));
        if let Some((name, k)) = named {
            let word = name.split('.').next().unwrap_or(&name);
            let text = format!(
                r"{word} is a LilyPond command and cannot be a name. Rename it everywhere, in the bars, the assembly and \score: write chordPart for example."
            );
            return issue.line(line(&toks[k])).at(&name).detail(text);
        }
    }
    match refused.category() {
        Category::Unterminated => {
            match open_group(&toks) {
                Some(Open::Group { name, from, next }) => {
                    let close = closer(&toks[from]);
                    // The closing sign stands behind a `%`.
                    let hidden = toks[from..next]
                        .iter()
                        .find(|t| t.kind == Kind::LineComment && t.text.contains(close));
                    if let (Some(c), Some(n)) = (hidden, identifier(&name)) {
                        let text = format!("The % on line {0} makes the rest of that line a comment, with the {close} in it. Move the comment to a line of its own above {n}, so that the {close} counts.", line(c));
                        return issue.line(line(c)).at(&name).detail(text);
                    }
                    let open = &toks[from].text;
                    let text = match identifier(&name) {
                    Some(n) => format!("{n} opens more {open} than it closes. Write the missing {close} before line {}.", line(&toks[next])),
                    None => format!("This {open} is never closed. Write the missing {close}."),
                };
                    issue.line(line(&toks[from])).at(&name).detail(text)
                }
                Some(Open::Token(k)) => {
                    let open = &toks[k].text;
                    let text = match toks[k].kind {
                    Kind::String => ODD_QUOTE.to_string(),
                    Kind::BlockComment => "The comment that starts here never ends. Write each comment as a % line.".to_string(),
                    _ => format!("This {open} is never closed. Write the missing {}.", closer(&toks[k])),
                };
                    let mut issue = issue.line(line(&toks[k])).detail(text);
                    issue.at = definition_before(&toks, k)
                        .and_then(|(n, _)| identifier(&n).map(str::to_string));
                    issue
                }
                None => issue,
            }
        }
        Category::Unbalanced => {
            let Some(k) = stop.filter(|k| *k < toks.len()) else {
                return issue;
            };
            let Some(x) = shown(&toks[k].text) else {
                return issue;
            };
            // `<< … >`: the single sign is the mistake, not the brace after it.
            if let Some((open, single)) = single_close(&toks[..k]) {
                let text = if toks
                    .get(single + 1)
                    .is_some_and(|t| t.kind == Kind::AngleClose)
                {
                    format!(
                        "The << of line {} is closed with > >. Write >> without a space.",
                        line(&toks[open])
                    )
                } else {
                    format!(
                        r"The << of line {} is closed with a single >. Write two voices as << {{ … }} \\ {{ … }} >>, and notes struck together as a chord, <c' e'>4.",
                        line(&toks[open])
                    )
                };
                let mut issue = issue.line(line(&toks[single])).detail(text);
                issue.at = definition_before(&toks, single)
                    .and_then(|(n, _)| identifier(&n).map(str::to_string));
                return issue;
            }
            match innermost(&toks[..k]) {
                // The signs fit: something else confused the parser.
                Some(open) if closer(&toks[open]) == x => issue,
                Some(open) => issue.detail(format!(
                    "This {x} meets the {} of line {}, which is still open. Close that first with {}, or remove the {x}.",
                    toks[open].text,
                    line(&toks[open]),
                    closer(&toks[open])
                )),
                None => issue.detail(format!(
                    "This {x} closes nothing. Remove it or write its opening sign."
                )),
            }
        }
        Category::DuplicateBar => {
            let Some((name, k)) = stop.and_then(|k| definition_before(&toks, k)) else {
                return issue;
            };
            let first = definitions(&toks)
                .into_iter()
                .find(|(n, _)| *n == name)
                .map(|(_, j)| j);
            let issue = issue.line(line(&toks[k]));
            match (identifier(&name), first) {
                (Some(n), Some(j)) if j < k => {
                    let text = format!("{n} is already defined on line {}. Keep one of the two, or give this bar its own number.", line(&toks[j]));
                    issue.detail(text)
                }
                _ => issue,
            }
        }
        Category::Unrepresentable => {
            const LENGTHS: &[&str] = &["1", "2", "4", "8", "16", "32", "64", "128"];
            match at_stop {
                Some(t)
                    if matches!(t.kind, Kind::Duration | Kind::Number)
                        && token(&t.text).is_some()
                        && !LENGTHS.contains(&t.text.as_str()) =>
                {
                    let text = if t.kind == Kind::Duration || t.text.parse::<u32>().is_ok() {
                        format!("{} is not a value Ariolos notation can hold here. A duration is 1, 2, 4, 8, 16, 32, 64 or 128; write one of these.", t.text)
                    } else {
                        "This number is too large. Write a smaller one.".to_string()
                    };
                    issue.what(&t.text).detail(text)
                }
                _ => issue,
            }
        }
        Category::Language => {
            let named = toks.windows(2).find(|w| {
                w[0].text == r"\language"
                    && w[1].kind == Kind::String
                    && w[1].text != r#""english""#
            });
            match named {
                Some(w) => {
                    let issue = issue.line(line(&w[0])).what(r"\language");
                    if w[1].text.eq_ignore_ascii_case(r#""english""#) {
                        issue.detail(r#"The language name stands in small letters. Write \language "english"."#.to_string())
                    } else {
                        issue
                    }
                }
                None => issue,
            }
        }
        Category::Malformed => match open_with(&toks) {
            Some(k) => {
                let mut issue = issue
                    .line(line(&toks[k]))
                    .what(r"\with")
                    .detail(r"The { of this \with is not closed. Write the missing } after its last setting, before the << or the music.".to_string());
                issue.at = Some(r"\score".to_string());
                issue
            }
            None => issue,
        },
        Category::NoLanguage => {
            // Text around the score, as a chat answer has it.
            let version = toks.iter().position(|t| t.text == r"\version");
            let language = toks.iter().any(|t| t.text == r"\language");
            let first = toks.iter().position(|t| !t.kind.is_comment());
            // The commands are there and cannot be read as written.
            let named = |k: usize| matches!(toks[k].name(), "version" | "language");
            let doubled =
                (1..toks.len()).find(|&k| named(k) && toks[k - 1].kind == Kind::VoiceSeparator);
            if let Some(k) = doubled {
                return issue.line(line(&toks[k])).detail(
                    r#"Two backslashes stand before a command. Write one: \version "2.26.0"."#
                        .to_string(),
                );
            }
            if let Some(f) = first.filter(|&f| toks[f].name() == "version") {
                let quoted = toks.get(f + 1).is_some_and(|t| t.kind == Kind::String);
                if toks[f].kind != Kind::Command || !quoted {
                    return issue.line(line(&toks[f])).detail(r#"This \version line is not complete. Write \version "2.26.0" with a backslash and quotes."#.to_string());
                }
            }
            if let Some(k) = (0..toks.len())
                .take(12)
                .find(|&k| toks[k].text == "language" && !language)
            {
                return issue.line(line(&toks[k])).detail(
                    r#"The backslash is missing here. Write \language "english"."#.to_string(),
                );
            }
            match (version, first) {
                (Some(v), Some(f)) if f < v && language && toks[f].kind != Kind::Command => {
                    let text = format!(
                        r"The file starts with text that is no music. Remove everything before \version on line {}.",
                        line(&toks[v])
                    );
                    issue.line(line(&toks[f])).detail(text)
                }
                _ if at_stop.is_some_and(|t| t.text == r"\include") => issue
                    .what(r"\include")
                    .detail(hint("include").unwrap_or_default().to_string()),
                _ => issue,
            }
        }
        _ => issue,
    }
}

fn opens(t: &Token) -> bool {
    matches!(t.kind, Kind::BraceOpen | Kind::SimOpen | Kind::AngleOpen)
}

fn closes(t: &Token) -> bool {
    matches!(t.kind, Kind::BraceClose | Kind::SimClose | Kind::AngleClose)
}

fn closer(t: &Token) -> &'static str {
    match t.kind {
        Kind::SimOpen => ">>",
        Kind::AngleOpen => ">",
        _ => "}",
    }
}

/// The sign that opens what `t` closes.
fn opener(t: &Token) -> Kind {
    match t.kind {
        Kind::SimClose => Kind::SimOpen,
        Kind::AngleClose => Kind::AngleOpen,
        _ => Kind::BraceOpen,
    }
}

/// Closes the nearest open group that `t` fits, with everything opened after it; a sign that
/// fits none closes nothing.
fn close(open: &mut Vec<usize>, toks: &[Token], t: &Token) {
    let kind = opener(t);
    if let Some(j) = open.iter().rposition(|&j| toks[j].kind == kind) {
        open.truncate(j);
    }
}

/// The last group opened in `toks` and not closed there.
fn innermost(toks: &[Token]) -> Option<usize> {
    let mut open = Vec::new();
    for (k, t) in toks.iter().enumerate() {
        if opens(t) {
            open.push(k);
        } else if closes(t) {
            close(&mut open, toks, t);
        }
    }
    open.last().copied()
}

/// A `<<` still open at the end of `toks` that a single `>` was to close, and that `>`.
fn single_close(toks: &[Token]) -> Option<(usize, usize)> {
    let sim = innermost(toks).filter(|&k| toks[k].kind == Kind::SimOpen)?;
    let mut chords = 0usize;
    for (k, t) in toks.iter().enumerate().skip(sim) {
        match t.kind {
            Kind::AngleOpen => chords += 1,
            Kind::AngleClose if chords == 0 => return Some((sim, k)),
            Kind::AngleClose => chords -= 1,
            _ => {}
        }
    }
    None
}

/// The line of the first text with a line break in it, where a quote is missing, and its
/// token. Inside a markup only a text that runs to the end of the file is one.
fn odd_quote(toks: &[Token], lines: &LineIndex) -> Option<(u32, usize)> {
    let broken = toks
        .iter()
        .position(|t| t.kind == Kind::String && t.text.contains('\n'));
    if let Some(k) = broken {
        return Some((lines.line(toks[k].start), k));
    }
    let k = toks.len().checked_sub(1)?;
    let last = &toks[k];
    if last.kind == Kind::String && (last.text.len() < 2 || !last.text.ends_with('"')) {
        return Some((lines.line(last.start), k));
    }
    if last.kind != Kind::Markup {
        return None;
    }
    // The quoted texts of the markup are every second part.
    let mut line = lines.line(last.start);
    for (j, part) in last.text.split('"').enumerate() {
        let breaks = u32::try_from(part.matches('\n').count()).ok()?;
        if j % 2 == 1 && breaks > 0 {
            return Some((line, k));
        }
        line += breaks;
    }
    None
}

/// The `\with` whose `{` is open where the music begins.
fn open_with(toks: &[Token]) -> Option<usize> {
    (0..toks.len()).find(|&k| {
        toks[k].text == r"\with"
            && toks.get(k + 1).is_some_and(|t| t.kind == Kind::BraceOpen)
            && toks[k + 2..]
                .iter()
                .find(|t| {
                    matches!(t.kind, Kind::BraceClose | Kind::SimOpen)
                        || matches!(t.text.as_str(), r"\new" | r"\layout" | r"\midi")
                })
                .is_some_and(|t| t.kind != Kind::BraceClose)
    })
}

/// The definitions that start a line: name (`mel.2`, `melody`) and index. The fields of a
/// block (`\header { title = … }`, `\with { … }`) are none.
pub(crate) fn definitions(toks: &[Token]) -> Vec<(String, usize)> {
    const BLOCKS: &[&str] = &[
        r"\header", r"\with", r"\layout", r"\midi", r"\paper", r"\score",
    ];
    let mut found = Vec::new();
    // Open groups inside a block; 0 outside one.
    let mut inside = 0usize;
    for (k, t) in toks.iter().enumerate() {
        if inside > 0 || (opens(t) && k > 0 && BLOCKS.contains(&toks[k - 1].text.as_str())) {
            if opens(t) {
                inside += 1;
            } else if closes(t) {
                inside -= 1;
            }
            continue;
        }
        if !(t.nl || k == 0) {
            continue;
        }
        // After an unclosed `\lyricmode {` the next names are syllables.
        if t.kind == Kind::Syllable && toks.get(k + 1).is_some_and(|e| e.text == "=") {
            let name = t.text.as_str();
            let part = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_alphanumeric());
            if name.splitn(2, '.').all(part) {
                found.push((name.to_string(), k));
            }
            continue;
        }
        if let Some((name, label, _)) = definition(&toks[k..]) {
            let name = match label {
                Some(l) => format!("{name}.{l}"),
                None => name,
            };
            found.push((name, k));
        }
    }
    found
}

/// The last definition of a bar or variable that starts before token `k`, unless a block
/// starts after it.
fn definition_before(toks: &[Token], k: usize) -> Option<(String, usize)> {
    let head = &toks[..k.min(toks.len())];
    let block = head
        .iter()
        .rposition(|t| t.nl && matches!(t.text.as_str(), r"\header" | r"\score"));
    definitions(head)
        .pop()
        .filter(|(_, d)| block.is_none_or(|b| b < *d))
}

enum Open {
    /// A definition whose groups stay open at the next one: its name, its first open group and
    /// the definition or `\score` after it.
    Group {
        name: String,
        from: usize,
        next: usize,
    },
    /// The string, comment or group that reaches the end of the text.
    Token(usize),
}

/// What stays open in a text that ends inside a construct.
fn open_group(toks: &[Token]) -> Option<Open> {
    let starts = definitions(toks);
    let mut current: Option<&str> = None;
    let mut open: Vec<usize> = Vec::new();
    for (k, t) in toks.iter().enumerate() {
        let start = starts
            .binary_search_by_key(&k, |(_, s)| *s)
            .ok()
            .map(|i| &starts[i]);
        // The next definition, or `\score`, begins while the value of `current` is open.
        if start.is_some() || (t.nl && t.text == r"\score") {
            if let (Some(name), Some(&from)) = (current, open.first()) {
                return Some(Open::Group {
                    name: name.to_string(),
                    from,
                    next: k,
                });
            }
            if open.is_empty() {
                current = start.map(|(n, _)| n.as_str());
            }
        }
        if opens(t) {
            open.push(k);
        } else if closes(t) {
            close(&mut open, toks, t);
        }
    }
    let last = toks.last()?;
    let unfinished = match last.kind {
        Kind::String => last.text.len() < 2 || !last.text.ends_with('"'),
        Kind::BlockComment => !last.text.ends_with("%}"),
        _ => false,
    };
    if unfinished {
        return Some(Open::Token(toks.len() - 1));
    }
    open.last().map(|&k| Open::Token(k))
}
