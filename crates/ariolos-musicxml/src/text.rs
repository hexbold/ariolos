//! Reading the LilyPond text the model keeps verbatim: strings, markups, symbols and the
//! arguments of commands such as `\mark`, `\after`, `\tag` or `\transpose`.

use ariolos_score::NoteNames;

use crate::timeline::{SPitch, TextRun};

/// `"a \"b\""` -> `a "b"`; other text is returned unchanged.
pub fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else {
                out.push(c);
            }
        }
        return out;
    }
    s.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Open,
    Close,
    Command(String),
    Word(String),
    Scheme(String),
}

fn markup_tokens(text: &str) -> Vec<Tok> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '{' {
            out.push(Tok::Open);
            i += 1;
        } else if c == '}' {
            out.push(Tok::Close);
            i += 1;
        } else if c == '"' {
            let mut s = String::new();
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                }
                s.push(chars[i]);
                i += 1;
            }
            i += 1;
            out.push(Tok::Word(s));
        } else if c == '#' {
            // A Scheme value: one balanced expression or one atom.
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i] == '#' || chars[i] == '\'' || chars[i] == '`') {
                i += 1;
            }
            // The Scheme reader skips whitespace: `\hspace # -1.0`.
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && chars[i] == '(' {
                let mut depth = 0usize;
                while i < chars.len() {
                    match chars[i] {
                        '(' => depth += 1,
                        ')' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                i += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
            } else if i < chars.len() && chars[i] == '"' {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    i += 1;
                }
                i += 1;
            } else {
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '}' {
                    i += 1;
                }
            }
            out.push(Tok::Scheme(
                chars[start..i.min(chars.len())].iter().collect(),
            ));
        } else if c == '\\' {
            let start = i;
            i += 1;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '-') {
                i += 1;
            }
            out.push(Tok::Command(chars[start + 1..i].iter().collect()));
        } else {
            let start = i;
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !matches!(chars[i], '{' | '}' | '"')
            {
                i += 1;
            }
            out.push(Tok::Word(chars[start..i].iter().collect()));
        }
    }
    out
}

#[derive(Clone, Copy, Default)]
struct Style {
    italic: bool,
    bold: bool,
    /// Inside `\dynamic`, and inside `\bracket`.
    dynamic: bool,
    bracket: bool,
}

/// Markup commands that take one markup argument and only change the font.
fn style_command(name: &str, style: Style) -> Option<Style> {
    let mut s = style;
    match name {
        "italic" => s.italic = true,
        "bold" => s.bold = true,
        "upright" => s.italic = false,
        "medium" => s.bold = false,
        "normal-text" | "roman" => {
            s.italic = false;
            s.bold = false;
        }
        "dynamic" => s.dynamic = true,
        "bracket" => s.bracket = true,
        "line" | "concat" | "box" | "circle" | "huge" | "large" | "small" | "tiny" | "teeny"
        | "normalsize" | "larger" | "smaller" | "sans" | "serif" | "typewriter" | "caps"
        | "smallCaps" | "center-align" | "left-align" | "right-align" | "general-align"
        | "column" | "center-column" | "left-column" | "right-column" | "fill-line"
        | "wordwrap" | "justify" | "underline" | "overtie" | "hspace" | "vspace" | "with-color"
        | "fontsize" | "magnify" | "abs-fontsize" | "raise" | "lower" | "translate" | "halign"
        | "override" | "whiteout" | "rounded-box" | "parenthesize" | "markup" | "number"
        | "simple" | "text" | "fontCaps" | "upright-text" => {}
        _ => return None,
    }
    Some(s)
}

struct MarkupReader {
    toks: Vec<Tok>,
    i: usize,
    words: Vec<(String, Style, bool)>,
    glyphs: Vec<String>,
    depth: usize,
}

impl MarkupReader {
    /// Reads one markup argument with the given style.
    fn arg(&mut self, style: Style, concat: bool) {
        if self.depth > 64 {
            self.i = self.toks.len();
            return;
        }
        let Some(t) = self.toks.get(self.i).cloned() else {
            return;
        };
        self.i += 1;
        match t {
            Tok::Open => {
                self.depth += 1;
                let mut first = true;
                while self.i < self.toks.len() && self.toks[self.i] != Tok::Close {
                    let before = self.words.len();
                    self.arg(style, concat && !first);
                    if concat && first && self.words.len() > before {
                        first = false;
                    }
                }
                self.i += 1;
                self.depth -= 1;
            }
            Tok::Close => {}
            Tok::Word(w) => self.words.push((w, style, concat)),
            Tok::Scheme(_) => {}
            Tok::Command(name) => {
                if name == "musicglyph" || name == "doubleflat" || name == "char" {
                    if let Some(Tok::Word(g)) = self.toks.get(self.i).cloned() {
                        self.glyphs.push(g);
                    }
                    self.i += 1;
                    return;
                }
                if name == "concat" {
                    self.arg(style, true);
                    return;
                }
                // Scheme arguments of the command are skipped.
                while let Some(Tok::Scheme(_)) = self.toks.get(self.i) {
                    self.i += 1;
                }
                match style_command(&name, style) {
                    Some(s) => self.arg(s, concat),
                    None => self.arg(style, concat),
                }
            }
        }
    }
}

/// Text runs of a markup (`\markup { \bold "x" y }`) or of a plain string.
pub fn markup_runs(text: &str) -> (Vec<TextRun>, Vec<String>) {
    let r = read_markup(text, Style::default());
    let mut runs: Vec<TextRun> = Vec::new();
    for (word, style, glued) in r.words {
        match runs.last_mut() {
            Some(last) if last.italic == style.italic && last.bold == style.bold => {
                if !glued {
                    last.text.push(' ');
                }
                last.text.push_str(&word);
            }
            _ => runs.push(TextRun {
                text: word,
                italic: style.italic,
                bold: style.bold,
            }),
        }
    }
    (runs, r.glyphs)
}

fn read_markup(text: &str, style: Style) -> MarkupReader {
    let mut r = MarkupReader {
        toks: markup_tokens(text),
        i: 0,
        words: Vec::new(),
        glyphs: Vec::new(),
        depth: 0,
    };
    while r.i < r.toks.len() {
        r.arg(style, false);
    }
    r
}

/// Text runs of a markup set in a base font (a lyric syllable under `\override
/// LyricText.font-shape = #'italic`): `\upright` and `\medium` take the base style off. A
/// run after a space keeps that space at its start, so the runs join to the printed text.
pub fn markup_runs_in(text: &str, italic: bool, bold: bool) -> Vec<TextRun> {
    let base = Style {
        italic,
        bold,
        ..Style::default()
    };
    let mut runs: Vec<TextRun> = Vec::new();
    for (word, style, glued) in read_markup(text, base).words {
        let sep = if glued { "" } else { " " };
        match runs.last_mut() {
            Some(last) if last.italic == style.italic && last.bold == style.bold => {
                last.text.push_str(sep);
                last.text.push_str(&word);
            }
            last => {
                let sep = if last.is_some() { sep } else { "" };
                runs.push(TextRun {
                    text: format!("{sep}{word}"),
                    italic: style.italic,
                    bold: style.bold,
                });
            }
        }
    }
    runs
}

/// Letters of LilyPond's dynamic font (`\dynamic sfz`).
fn is_dynamic_word(w: &str) -> bool {
    !w.is_empty()
        && w.chars()
            .all(|c| matches!(c, 'p' | 'm' | 'f' | 'r' | 's' | 'z' | 'n'))
}

/// A markup with `\dynamic` signs (`\markup { \dynamic p \italic dolce }`): its dynamics and
/// words in order, and whether a dynamic is in `\bracket` (editorial). `None` without one.
pub fn markup_dynamics(text: &str) -> Option<(Vec<crate::timeline::DynPart>, bool)> {
    use crate::timeline::DynPart;
    let mut r = MarkupReader {
        toks: markup_tokens(text),
        i: 0,
        words: Vec::new(),
        glyphs: Vec::new(),
        depth: 0,
    };
    while r.i < r.toks.len() {
        r.arg(Style::default(), false);
    }
    if !r
        .words
        .iter()
        .any(|(w, s, _)| s.dynamic && is_dynamic_word(w))
    {
        return None;
    }
    let mut parts: Vec<DynPart> = Vec::new();
    let mut editorial = false;
    for (word, style, glued) in r.words {
        if style.dynamic && is_dynamic_word(&word) {
            editorial |= style.bracket;
            parts.push(DynPart::Dynamic(word));
            continue;
        }
        match parts.last_mut() {
            Some(DynPart::Words(last))
                if last.italic == style.italic && last.bold == style.bold =>
            {
                if !glued {
                    last.text.push(' ');
                }
                last.text.push_str(&word);
            }
            _ => parts.push(DynPart::Words(TextRun {
                text: word,
                italic: style.italic,
                bold: style.bold,
            })),
        }
    }
    Some((parts, editorial))
}

/// The two `\rhythm { .. }` groups of a metric relation in a tempo markup
/// (`\markup { \rhythm { 8[ 8] } = \rhythm { \tuplet 3/2 { 4 8 } } }`) and the markup text
/// left without them; `None` unless the markup is such a relation.
pub fn markup_rhythm_relation(
    text: &str,
) -> Option<(
    Vec<crate::timeline::MetNote>,
    Vec<crate::timeline::MetNote>,
    String,
)> {
    const CMD: &str = "\\rhythm";
    let a = text.find(CMD)?;
    let (left, after_left) = braced(&text[a + CMD.len()..])?;
    let rest = after_left.trim_start().strip_prefix('=')?.trim_start();
    let right_src = rest.strip_prefix(CMD)?;
    let (right, tail) = braced(right_src)?;
    let remainder = format!("{}{}", &text[..a], tail);
    Some((rhythm_notes(left)?, rhythm_notes(right)?, remainder))
}

/// The content of a `{ .. }` group at the start of `s` (after spaces) and the text after it.
fn braced(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let body = s.strip_prefix('{')?;
    let mut depth = 1usize;
    for (i, c) in body.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&body[..i], &body[i + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// Durations of a `\rhythm` group: `4`, `8.`, `16[`, `8]`, `\tuplet 3/2 { .. }` (one level).
fn rhythm_notes(src: &str) -> Option<Vec<crate::timeline::MetNote>> {
    use crate::timeline::{MetNote, NoteType, Side, Written};
    const MAX: usize = 64;
    let spaced = src.replace('{', " { ").replace('}', " } ");
    let mut toks = spaced.split_whitespace();
    let mut notes: Vec<MetNote> = Vec::new();
    // Beam brackets (note index of `[`, of `]`) and tuplets (first, last, actual, normal).
    let mut beams: Vec<(usize, usize)> = Vec::new();
    let mut open_beam: Option<usize> = None;
    let mut tuplets: Vec<(usize, usize, u32, u32)> = Vec::new();
    let mut tuplet: Option<(usize, u32, u32)> = None;
    while let Some(t) = toks.next() {
        if notes.len() > MAX {
            return None;
        }
        match t {
            "\\tuplet" => {
                let (n, d) = toks.next()?.split_once('/')?;
                let (actual, normal) = (n.parse().ok()?, d.parse().ok()?);
                if tuplet.is_some() || toks.next()? != "{" || actual == 0 || normal == 0 {
                    return None;
                }
                tuplet = Some((notes.len(), actual, normal));
            }
            "}" => {
                let (first, actual, normal) = tuplet.take()?;
                if notes.len() > first {
                    tuplets.push((first, notes.len() - 1, actual, normal));
                }
            }
            _ => {
                let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
                let rest = &t[digits.len()..];
                let dots = rest.chars().take_while(|c| *c == '.').count();
                let marks = &rest[dots..];
                let n: u32 = digits.parse().ok()?;
                if !n.is_power_of_two()
                    || n > 128
                    || dots > 3
                    || marks.chars().any(|c| c != '[' && c != ']')
                {
                    return None;
                }
                let i = notes.len();
                if marks.contains('[') {
                    open_beam = Some(i);
                }
                if marks.contains(']') {
                    beams.push((open_beam.take()?, i));
                }
                notes.push(MetNote {
                    written: Written {
                        ty: NoteType::Frac(n),
                        dots: dots as u8,
                    },
                    beams: Vec::new(),
                    tuplet: None,
                });
            }
        }
    }
    if notes.is_empty() || tuplet.is_some() || open_beam.is_some() {
        return None;
    }
    for (a, b) in beams {
        let counts: Vec<u32> = notes[a..=b].iter().map(|n| n.written.ty.beams()).collect();
        for (k, states) in crate::notation::beam_states(&counts)
            .into_iter()
            .enumerate()
        {
            notes[a + k].beams = states;
        }
    }
    for (a, b, actual, normal) in tuplets {
        notes[a].tuplet = Some((Side::Start, actual, normal));
        if b > a {
            notes[b].tuplet = Some((Side::Stop, actual, normal));
        }
    }
    Some(notes)
}

/// `\markup { \finger "54" }`, a markup that is only a fingering: its text.
pub fn markup_fingering(text: &str) -> Option<String> {
    let toks: Vec<Tok> = markup_tokens(text)
        .into_iter()
        .filter(|t| !matches!(t, Tok::Open | Tok::Close))
        .filter(|t| !matches!(t, Tok::Command(c) if c == "markup"))
        .collect();
    match toks.as_slice() {
        [Tok::Command(c), Tok::Word(w)] if c == "finger" && !w.is_empty() => Some(w.clone()),
        _ => None,
    }
}

/// A header value: `"text"`, `\markup ...` or a Scheme string; `None` for `##f` and empty.
pub fn header_value(value: &str) -> Option<Vec<TextRun>> {
    let v = value.trim();
    if v.is_empty() || v == "##f" || v == "#f" {
        return None;
    }
    let runs = if v.starts_with('"') {
        let t = unquote(v);
        if t.is_empty() {
            return None;
        }
        vec![TextRun {
            text: t,
            italic: false,
            bold: false,
        }]
    } else if let Some(rest) = v.strip_prefix('#') {
        let t = unquote(rest);
        if t.is_empty() || t.starts_with('#') {
            return None;
        }
        vec![TextRun {
            text: t,
            italic: false,
            bold: false,
        }]
    } else {
        markup_runs(v).0
    };
    (!runs.is_empty()).then_some(runs)
}

/// Symbols of a tag argument: `layout`, `#'layout`, `#'(a b)`, `\tag #'(a b)`.
pub fn tag_symbols(text: &str) -> Vec<String> {
    let mut t = text.trim();
    for prefix in [
        "\\tag",
        "\\keepWithTag",
        "\\removeWithTag",
        "\\pushToTag",
        "\\appendToTag",
    ] {
        if let Some(rest) = t.strip_prefix(prefix) {
            t = rest.trim();
        }
    }
    let t = t.trim_start_matches(['#', '\'', '`']);
    let t = t.trim_start_matches('(').trim_end_matches(')');
    t.split(|c: char| c.is_whitespace() || c == ',' || c == '.')
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_start_matches('\'').to_string())
        .collect()
}

/// An absolute pitch token such as `bf,` or `cs''` in the given note-name language.
pub fn pitch_token(text: &str, names: NoteNames) -> Option<SPitch> {
    let t = text.trim();
    let name_end = t
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_lowercase() || *c == '-'))
        .map(|(i, _)| i)
        .unwrap_or(t.len());
    let (name, rest) = t.split_at(name_end);
    let (step, alter) = names.pitch(name)?;
    let mut octave: i32 = 3;
    for c in rest.chars() {
        match c {
            '\'' => octave += 1,
            ',' => octave -= 1,
            '!' | '?' => {}
            _ => return None,
        }
    }
    if !(-10..=20).contains(&octave) {
        return None;
    }
    Some(SPitch {
        step: crate::interp::step_index(step),
        alter,
        octave: octave as i8,
    })
}

/// The words of a command's verbatim text after its name, e.g. `\volta 1,2` -> `["1,2"]`.
pub fn command_args(text: &str) -> Vec<String> {
    let t = text.trim();
    let t = match t.strip_prefix('\\') {
        Some(rest) => rest
            .find(char::is_whitespace)
            .map(|i| &rest[i..])
            .unwrap_or(""),
        None => t,
    };
    t.split_whitespace().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markups_become_styled_runs() {
        let (runs, _) = markup_runs("\\markup { \\italic \"cresc.\" }");
        assert_eq!(runs.len(), 1);
        assert!(runs[0].italic && !runs[0].bold);
        assert_eq!(runs[0].text, "cresc.");
        let (runs, _) = markup_runs("\\markup { \\bold Solo und so \\italic dolce }");
        assert_eq!(runs.len(), 3);
        assert!(runs[0].bold && runs[0].text == "Solo");
        assert!(!runs[1].bold && !runs[1].italic && runs[1].text == "und so");
        assert!(runs[2].italic && runs[2].text == "dolce");
        let (_, glyphs) = markup_runs("\\markup { \\musicglyph \"scripts.segno\" }");
        assert_eq!(glyphs, vec!["scripts.segno".to_string()]);
        let (runs, _) = markup_runs("\\markup \\concat { a b }");
        assert_eq!(runs[0].text, "ab");
    }

    #[test]
    fn swing_relation_of_two_rhythms() {
        use crate::timeline::Side;
        let (left, right, rest) = markup_rhythm_relation(
            "\\markup { \\rhythm { 8[ 8] } = \\rhythm { \\tuplet 3/2 { 4 8 } } }",
        )
        .unwrap();
        assert_eq!(left.len(), 2);
        assert_eq!(left[0].beams, vec![(1, "begin")]);
        assert_eq!(left[1].beams, vec![(1, "end")]);
        assert_eq!(right[0].written.ty.name(), "quarter");
        assert_eq!(right[0].tuplet, Some((Side::Start, 3, 2)));
        assert_eq!(right[1].tuplet, Some((Side::Stop, 3, 2)));
        assert!(markup_runs(&rest).0.is_empty());
        assert!(markup_rhythm_relation("\\markup { Allegro }").is_none());
        assert!(markup_rhythm_relation("\\markup { \\rhythm { c8 } = \\rhythm { 4 } }").is_none());
    }

    #[test]
    fn dynamics_inside_markups() {
        use crate::timeline::DynPart;
        let (parts, editorial) =
            markup_dynamics("\\markup { \\dynamic p \\italic \"dolce\" }").unwrap();
        assert!(!editorial);
        assert_eq!(parts[0], DynPart::Dynamic("p".into()));
        assert!(matches!(&parts[1], DynPart::Words(r) if r.text == "dolce" && r.italic));
        let (parts, editorial) = markup_dynamics("\\markup { \\bracket { \\dynamic f } }").unwrap();
        assert!(editorial && parts == vec![DynPart::Dynamic("f".into())]);
        let (parts, _) = markup_dynamics("\\markup { \\italic \"più\" \\dynamic f }").unwrap();
        assert!(matches!(&parts[0], DynPart::Words(r) if r.text == "più"));
        assert_eq!(parts[1], DynPart::Dynamic("f".into()));
        assert!(markup_dynamics("\\markup { \\italic \"espress.\" }").is_none());
        // A word of another font inside \dynamic stays a word.
        assert!(markup_dynamics("\\markup { \\dynamic \"subito\" }").is_none());
    }

    #[test]
    fn values_and_tokens() {
        assert_eq!(header_value("##f"), None);
        assert_eq!(header_value("\"A\"").unwrap()[0].text, "A");
        assert_eq!(tag_symbols("#'(layout midi)"), vec!["layout", "midi"]);
        assert_eq!(tag_symbols("\\tag #'layout"), vec!["layout"]);
        let p = pitch_token("bf,", NoteNames::English).unwrap();
        let q = pitch_token("b,", NoteNames::Deutsch).unwrap();
        assert_eq!((q.step, q.alter, q.octave), (6, -2, 2));
        assert_eq!((p.step, p.alter, p.octave), (6, -2, 2));
        assert_eq!(command_args("\\volta 1,2"), vec!["1,2"]);
    }
}
