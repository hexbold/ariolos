//! Lyric syllables placed on notes the way `\lyricsto` aligns them: one syllable per note,
//! none on rests, grace notes, notes inside a slur, a tie or (with automatic beaming off) a
//! manual beam after its first note, or notes of a `<< .. \\ .. >>` first branch (a Voice
//! context of its own). A chord takes one syllable. `\set ignoreMelismata = ##t` gives
//! every note a syllable until it is unset (read, as LilyPond reads it, with the syllable
//! after it, so it decides from the following note on); `\melisma` .. `\melismaEnd` holds
//! notes; `melismaBusyProperties` chooses which of `\melisma`, slurs, ties and beams hold a
//! melisma; `\set stanza` names the verse; `\set associatedVoice` moves the line to another
//! voice; `includeGraceNotes` gives grace notes syllables. `\markup` syllables and
//! `\override LyricText.font-shape` / `font-series` (italic, bold) set the syllables' font.
//! An interior `~` separates elided text groups on the same note; the export keeps each
//! group's syllabic value and writes `<elision>` between them.

use ariolos_lex::{Class, Kind, Mode, Token};
use ariolos_score::model::Syllable;

use crate::error::{ExportError, R};
use crate::interp::dur_len;
use crate::q::Q;
use crate::text;
use crate::timeline::{EvKind, Event, LyricSyl, MelismaBusy, Side, TextRun};

/// Syllables one lyric line may hold after unfolding repeats.
const MAX_SYLLABLES: usize = 100_000;
/// Nesting of braces and repeats inside lyric text.
const MAX_NESTING: usize = 64;

#[derive(Clone)]
pub struct Word {
    /// The text; for a `\markup` syllable its markup source.
    text: Option<String>,
    markup: bool,
    hyphen: bool,
    extend: bool,
    dur: Option<Q>,
}

/// One entry of a lyric line: a syllable (or skip), or a Lyrics context setting that applies
/// from the next syllable on.
#[derive(Clone)]
pub enum Syl {
    Word(Word),
    /// `\set stanza = ..`; `None` for `\unset stanza`.
    Stanza(Option<String>),
    /// `\set ignoreMelismata = ##t` / `##f`, `\unset ignoreMelismata`.
    IgnoreMelismata(bool),
    /// `\set associatedVoice = "name"`: the line follows that voice after the next syllable.
    AssociatedVoice(String),
    /// `\set includeGraceNotes = ##t` / `##f`, `\unset includeGraceNotes`.
    IncludeGraceNotes(bool),
    /// `\override LyricText.font-shape = #'italic` (`bold`: `font-series = #'bold`); `on` is
    /// false for any other value and for `\revert`; `once` only for the next syllable.
    Font {
        bold: bool,
        on: bool,
        once: bool,
    },
}

impl Syl {
    /// The voice a `\set associatedVoice` names.
    pub fn voice(&self) -> Option<&str> {
        match self {
            Syl::AssociatedVoice(n) => Some(n),
            _ => None,
        }
    }
}

fn word(text: Option<String>, dur: Option<Q>) -> Syl {
    Syl::Word(Word {
        text,
        markup: false,
        hyphen: false,
        extend: false,
        dur,
    })
}

fn last_word(out: &mut [Syl]) -> Option<&mut Word> {
    out.iter_mut().rev().find_map(|s| match s {
        Syl::Word(w) => Some(w),
        _ => None,
    })
}

fn push(out: &mut Vec<Syl>, s: Syl) -> R<()> {
    if out.len() >= MAX_SYLLABLES {
        return Err(ExportError::limit("too many lyric syllables"));
    }
    out.push(s);
    Ok(())
}

/// The text of a syllable token: a quoted string loses its quotes and escapes; in an
/// unquoted word `_` stands for a space (`Che_in` is sung on one note as "Che in").
fn syllable_text(raw: &str) -> String {
    if raw.trim_start().starts_with('"') {
        text::unquote(raw)
    } else {
        raw.replace('_', " ")
    }
}

/// Words of `\lyricsto "v" { ... }` that the parser read outside lyric mode: verbatim words,
/// `--`, `__`, `_`, and words that happen to be note names.
pub fn push_word(word_text: &str, out: &mut Vec<Syl>) {
    let w = word_text.trim();
    match w {
        "--" => {
            if let Some(last) = last_word(out) {
                last.hyphen = true;
            }
        }
        "__" => {
            if let Some(last) = last_word(out) {
                last.extend = true;
            }
        }
        "_" => out.push(word(None, None)),
        "" => {}
        _ => {
            let text = if w.starts_with('"') {
                text::unquote(w)
            } else {
                // A duration suffix (`la4`, `la8.`) is not text; punctuation is.
                let no_dots = w.trim_end_matches('.');
                let no_digits = no_dots.trim_end_matches(|c: char| c.is_ascii_digit());
                if no_digits.len() < no_dots.len() {
                    syllable_text(no_digits)
                } else {
                    syllable_text(w)
                }
            };
            if text.is_empty() || text.starts_with('\\') {
                return;
            }
            out.push(word(Some(text), None));
        }
    }
}

/// The value of `\set melismaBusyProperties = #'(slurMelismaBusy ..)`; `None` (`\unset`)
/// restores the default. A value that is no quoted symbol list is not understood.
pub fn melisma_busy(value: Option<&str>) -> Option<MelismaBusy> {
    let Some(v) = value else {
        return Some(MelismaBusy::default());
    };
    let list = v
        .trim()
        .strip_prefix('#')?
        .trim_start()
        .strip_prefix('\'')?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let mut busy = MelismaBusy {
        manual: false,
        slur: false,
        tie: false,
        beam: false,
    };
    for name in list.split_whitespace() {
        match name {
            "melismaBusy" => busy.manual = true,
            "slurMelismaBusy" => busy.slur = true,
            "tieMelismaBusy" => busy.tie = true,
            "beamMelismaBusy" => busy.beam = true,
            _ => {}
        }
    }
    Some(busy)
}

/// A Lyrics context setting the parser read outside lyric mode (`\set stanza = "1."`,
/// `\unset ignoreMelismata`).
pub fn push_setting(src: &str, out: &mut Vec<Syl>) -> R<()> {
    read_lyric_source(src, out).map(|_| ())
}

/// The syllables of one `\lyricmode` block. Commands the model keeps as text (`\set`,
/// `\unset`, `\skip`, `\repeat`, braced groups) are read with the lexer in lyric mode.
pub fn syllables(items: &[&Syllable], out: &mut Vec<Syl>) -> R<()> {
    let mut k = 0;
    while k < items.len() {
        match items[k] {
            Syllable::Text(t) => {
                push(
                    out,
                    Syl::Word(Word {
                        text: Some(syllable_text(&t.text)),
                        markup: false,
                        hyphen: t.hyphen.is_some(),
                        extend: t.extender.is_some(),
                        dur: match &t.dur {
                            Some(d) => Some(dur_len(d)?),
                            None => None,
                        },
                    }),
                )?;
                k += 1;
            }
            Syllable::Skip(_) => {
                push(out, word(None, None))?;
                k += 1;
            }
            Syllable::Comment(_) => k += 1,
            Syllable::Lily(_) => {
                // A run of verbatim items is one stretch of lyric source (`\repeat`,
                // `unfold`, `3`, `{ \skip 1 }`).
                let mut run = String::new();
                while k < items.len() {
                    match items[k] {
                        Syllable::Lily(l) => {
                            run.push_str(&l.lily);
                            run.push('\n');
                        }
                        Syllable::Comment(_) => {}
                        _ => break,
                    }
                    k += 1;
                }
                if let Some(count) = read_lyric_source(&run, out)? {
                    // `\repeat unfold n` before a single syllable: the syllable n times.
                    if let Some(next) = items.get(k) {
                        let mark = out.len();
                        syllables(&[*next], out)?;
                        k += 1;
                        repeat_tail(out, mark, count)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Repeats `out[mark..]` so that it stands `count` times.
fn repeat_tail(out: &mut Vec<Syl>, mark: usize, count: u32) -> R<()> {
    let body: Vec<Syl> = out.drain(mark..).collect();
    push_repeat(out, &body, &[], true, count)
}

/// The syllables of a repeat. `\repeat unfold n` sings the body n times, each pass followed
/// by its alternative: with fewer alternatives than passes the first serves the earliest
/// passes, surplus alternatives are dropped (as LilyPond unfolds them). Other repeats sing
/// the body once and then every alternative.
pub fn push_repeat(
    out: &mut Vec<Syl>,
    body: &[Syl],
    alts: &[Vec<Syl>],
    unfold: bool,
    count: u32,
) -> R<()> {
    if !unfold {
        for s in body.iter().chain(alts.iter().flatten()) {
            push(out, s.clone())?;
        }
        return Ok(());
    }
    let passes = count.max(1) as usize;
    for pass in 0..passes {
        for s in body {
            push(out, s.clone())?;
        }
        if !alts.is_empty() {
            let k = pass.min((pass + alts.len()).saturating_sub(passes));
            for s in &alts[k] {
                push(out, s.clone())?;
            }
        }
    }
    Ok(())
}

/// Refuses a source with a lyric-mode `\set` or `\override` whose property path holds `=`
/// (`\set ignoreMelismata=##t`). In lyrics the path and a glued `=` are one syllable, and
/// LilyPond refuses the setting ("not a key"); read on, the export would sing the path or
/// lose the verse.
pub fn refuse_glued_settings(tokens: &[Token]) -> R<()> {
    let mut prev: Option<&Token> = None;
    for t in tokens.iter().filter(|t| !t.kind.is_comment()) {
        let setting = prev.is_some_and(|p| {
            p.kind == Kind::Command
                && p.mode == Mode::Lyric
                && matches!(p.text.as_str(), "\\set" | "\\override")
        });
        if setting && t.kind == Kind::Syllable && t.text.contains('=') {
            return Err(ExportError::unsupported(
                "a lyric \\set or \\override whose property is glued to =",
            ));
        }
        prev = Some(t);
    }
    Ok(())
}

/// A `\lyricmode { … }` block kept as text: the words between its braces, read as lyric-mode
/// source, so that braces and commands are never sung.
pub fn push_lyric_block(lily: &str, out: &mut Vec<Syl>) -> R<()> {
    let inner = lily
        .strip_prefix("\\lyricmode")
        .map(str::trim)
        .and_then(|s| s.strip_prefix('{'))
        .and_then(|s| s.strip_suffix('}'));
    match inner {
        Some(src) => read_lyric_source(src, out).map(|_| ()),
        None => {
            for w in lily.split_whitespace() {
                push_word(w, out);
            }
            Ok(())
        }
    }
}

/// Reads lyric-mode source. Returns the count of a trailing `\repeat unfold n` whose body
/// follows outside this text.
fn read_lyric_source(src: &str, out: &mut Vec<Syl>) -> R<Option<u32>> {
    let toks = ariolos_lex::tokenize(&format!("\\lyricmode {{\n{src}\n}}"));
    // Skip `\lyricmode {`; the matching `}` ends the text.
    let mut r = Reader {
        toks: &toks,
        i: 2,
        end: toks.len().saturating_sub(1),
        pending: None,
        once: false,
        undo: false,
    };
    while r.i < r.end {
        r.element(out, 0)?;
    }
    Ok(r.pending)
}

struct Reader<'a> {
    toks: &'a [Token],
    i: usize,
    end: usize,
    pending: Option<u32>,
    /// `\once` / `\undo` before the next `\override`.
    once: bool,
    undo: bool,
}

fn is_open(k: Kind) -> bool {
    matches!(k, Kind::BraceOpen | Kind::SimOpen)
}

fn is_close(k: Kind) -> bool {
    matches!(k, Kind::BraceClose | Kind::SimClose)
}

impl Reader<'_> {
    fn kind(&self) -> Option<Kind> {
        (self.i < self.end).then(|| self.toks[self.i].kind)
    }

    fn text(&self) -> &str {
        &self.toks[self.i].text
    }

    /// A duration after a syllable (`4`, `2.`, `\breve`, `4*3/2`), or with `number` the
    /// argument of `\skip`, whose digits are a number.
    fn duration(&mut self, number: bool) -> R<Option<Q>> {
        let length = match self.kind() {
            Some(Kind::Duration) => true,
            Some(Kind::Number) => number,
            _ => false,
        };
        if !length {
            return Ok(None);
        }
        let base = match self.text() {
            "\\breve" => Q::int(2),
            "\\longa" => Q::int(4),
            "\\maxima" => Q::int(8),
            t => match t.parse::<i128>() {
                Ok(n) if n > 0 && n <= 1024 && n.count_ones() == 1 => Q::new(1, n)?,
                _ => {
                    self.i += 1;
                    return Ok(None);
                }
            },
        };
        self.i += 1;
        let (mut len, mut add) = (base, base);
        while self.kind() == Some(Kind::Dot) {
            add = add.mul(Q::new(1, 2)?)?;
            len = len.add(add)?;
            self.i += 1;
        }
        while self.kind() == Some(Kind::Scale) {
            let t = self.text().trim_start_matches('*');
            let (n, m) = t.split_once('/').unwrap_or((t, "1"));
            if let (Ok(n), Ok(m)) = (n.parse::<u32>(), m.parse::<u32>()) {
                if n > 0 && m > 0 {
                    len = len.mul(Q::new(i128::from(n), i128::from(m))?)?;
                }
            }
            self.i += 1;
        }
        Ok(Some(len))
    }

    /// The parts of a property path (`Lyrics.LyricText.font-shape`). In lyric mode an
    /// unspaced path is one syllable.
    fn path(&mut self) -> Vec<String> {
        if self.kind() != Some(Kind::Syllable) {
            return Vec::new();
        }
        let path = self.text().split('.').map(str::to_string).collect();
        self.i += 1;
        path
    }

    /// `[Context.]property` after `\set` or `\unset`.
    fn property(&mut self) -> Option<String> {
        let mut path = self.path();
        (path.len() <= 2).then(|| path.pop()).flatten()
    }

    fn element(&mut self, out: &mut Vec<Syl>, depth: usize) -> R<()> {
        if depth > MAX_NESTING {
            return Err(ExportError::limit("lyrics are nested too deeply"));
        }
        let Some(kind) = self.kind() else {
            return Ok(());
        };
        let text = self.text().to_string();
        self.i += 1;
        // `\once` and `\undo` apply to the command right after them.
        let (once, undo) = (
            std::mem::take(&mut self.once),
            std::mem::take(&mut self.undo),
        );
        match kind {
            k if is_open(k) => {
                while let Some(k) = self.kind() {
                    if is_close(k) {
                        self.i += 1;
                        break;
                    }
                    self.element(out, depth + 1)?;
                }
            }
            Kind::Syllable | Kind::String => {
                let dur = self.duration(false)?;
                push(out, word(Some(syllable_text(&text)), dur))?;
            }
            Kind::Markup => {
                // The font is settled where the syllable is placed (`LineState`).
                let empty = text::markup_runs_in(&text, false, false).is_empty();
                let dur = self.duration(false)?;
                push(
                    out,
                    Syl::Word(Word {
                        text: (!empty).then_some(text),
                        markup: true,
                        hyphen: false,
                        extend: false,
                        dur,
                    }),
                )?;
            }
            Kind::LyricHyphen => {
                if let Some(w) = last_word(out) {
                    w.hyphen = true;
                }
            }
            Kind::LyricExtender => {
                if let Some(w) = last_word(out) {
                    w.extend = true;
                }
            }
            Kind::LyricMelisma => {
                let dur = self.duration(false)?;
                push(out, word(None, dur))?;
            }
            Kind::Command if text == "\\skip" => {
                let dur = self.duration(true)?;
                push(out, word(None, dur))?;
            }
            Kind::Command if text == "\\set" => {
                let prop = self.property();
                if self.kind() == Some(Kind::Equals) {
                    self.i += 1;
                }
                let value = self.kind().map(|k| (k, self.text().to_string()));
                if value.is_some() {
                    self.i += 1;
                }
                match (prop.as_deref(), value) {
                    (Some("stanza"), Some((Kind::Markup, v))) => {
                        let t = text::markup_runs(&v)
                            .0
                            .iter()
                            .map(|r| r.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" ");
                        push(out, Syl::Stanza((!t.is_empty()).then_some(t)))?;
                    }
                    (Some("stanza"), Some((_, v))) => {
                        let t = syllable_text(&v);
                        // Keep an explicit empty label distinct from an unset stanza:
                        // `name=""` carries the reset through a MusicXML round trip.
                        push(out, Syl::Stanza(Some(t)))?;
                    }
                    (Some("ignoreMelismata"), Some((_, v))) => {
                        push(out, Syl::IgnoreMelismata(v.trim() != "##f"))?;
                    }
                    (Some("includeGraceNotes"), Some((_, v))) => {
                        push(out, Syl::IncludeGraceNotes(v.trim() == "##t"))?;
                    }
                    (Some("associatedVoice"), Some((_, v))) => {
                        let n = syllable_text(v.trim_start_matches('#'));
                        if !n.is_empty() {
                            push(out, Syl::AssociatedVoice(n))?;
                        }
                    }
                    _ => {}
                }
            }
            Kind::Command if text == "\\unset" => match self.property().as_deref() {
                Some("stanza") => push(out, Syl::Stanza(None))?,
                Some("ignoreMelismata") => push(out, Syl::IgnoreMelismata(false))?,
                Some("includeGraceNotes") => push(out, Syl::IncludeGraceNotes(false))?,
                _ => {}
            },
            Kind::Command if text == "\\once" => (self.once, self.undo) = (true, undo),
            Kind::Command if text == "\\undo" => (self.once, self.undo) = (once, true),
            Kind::Command if text == "\\override" || text == "\\revert" => {
                // `\override [Lyrics.]Grob.property = value`: the value is no syllable.
                let revert = text == "\\revert";
                let mut path = self.path();
                let prop = path.pop().filter(|_| path.len() <= 2);
                let grob = path.pop();
                let mut value = None;
                if !revert && self.kind() == Some(Kind::Equals) {
                    self.i += 1;
                    if self.kind().is_some() {
                        value = Some(self.text().trim().to_string());
                        self.i += 1;
                    }
                }
                let bold = match prop.as_deref() {
                    Some("font-series") => true,
                    Some("font-shape") => false,
                    _ => return Ok(()),
                };
                if grob.as_deref() != Some("LyricText") {
                    return Ok(());
                }
                let on = match value.as_deref() {
                    _ if revert || undo => false,
                    Some(v) => v == if bold { "#'bold" } else { "#'italic" },
                    None => return Ok(()),
                };
                push(out, Syl::Font { bold, on, once })?;
            }
            Kind::Command if text == "\\tweak" => {
                // `\tweak [Grob.]property value`; the path is one syllable.
                self.i = (self.i + 2).min(self.end);
            }
            Kind::Command if text == "\\with" && self.kind().is_some_and(is_open) => {
                let mut scratch = Vec::new();
                self.element(&mut scratch, depth + 1)?;
            }
            Kind::Command if text == "\\lyricsto" && self.kind() == Some(Kind::String) => {
                self.i += 1;
            }
            Kind::Command if text == "\\new" || text == "\\context" => {
                if self.kind() == Some(Kind::Syllable)
                    && ariolos_lex::words::is(self.text(), Class::ContextName)
                {
                    self.i += 1;
                }
                if self.kind() == Some(Kind::Equals) {
                    self.i = (self.i + 2).min(self.end);
                }
            }
            Kind::Command if text == "\\repeat" => {
                // `\repeat unfold 3`: in lyric mode the type is a syllable, and its count
                // the length written after it.
                let mut unfold = false;
                if self.kind() == Some(Kind::Syllable) {
                    unfold = self.text() == "unfold";
                    self.i += 1;
                }
                let mut count = 1u32;
                if matches!(self.kind(), Some(Kind::Duration | Kind::Number))
                    && self.text().bytes().all(|b| b.is_ascii_digit())
                {
                    count = self.text().parse::<u32>().unwrap_or(1);
                    self.i += 1;
                }
                let count = if unfold { count.clamp(1, 100) } else { 1 };
                if self.kind().is_none() {
                    self.pending = Some(count);
                    return Ok(());
                }
                let mut body = Vec::new();
                self.element(&mut body, depth + 1)?;
                // `\alternative { { .. } { .. } }`: one entry per alternative.
                let mut alts = Vec::new();
                if self.kind().is_some() && self.text() == "\\alternative" {
                    self.i += 1;
                    if self.kind().is_some_and(is_open) {
                        self.i += 1;
                        while let Some(k) = self.kind() {
                            if is_close(k) {
                                self.i += 1;
                                break;
                            }
                            let mut alt = Vec::new();
                            self.element(&mut alt, depth + 1)?;
                            if !alt.is_empty() {
                                alts.push(alt);
                            }
                        }
                    }
                }
                push_repeat(out, &body, &alts, unfold, count)?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn syllable(
    out: &mut Vec<LyricSyl>,
    w: &Word,
    verse: u32,
    prev_hyphen: bool,
    name: &Option<String>,
    italic: bool,
    bold: bool,
) {
    let Some(text) = &w.text else {
        return;
    };
    let runs = if w.markup {
        vec![text::markup_runs_in(text, italic, bold)]
    } else {
        text.split('~')
            .map(|part| {
                vec![TextRun {
                    text: part.to_string(),
                    italic,
                    bold,
                }]
            })
            .collect()
    };
    let syllabic = match (prev_hyphen, w.hyphen) {
        (false, false) => "single",
        (false, true) => "begin",
        (true, true) => "middle",
        (true, false) => "end",
    };
    out.push(LyricSyl {
        verse,
        text: runs,
        syllabic,
        extend: w.extend,
        name: name.clone(),
        above: false,
    });
}

/// Line settings read so far.
#[derive(Default)]
struct LineState {
    stanza: Option<String>,
    ignore_melismata: bool,
    include_graces: bool,
    prev_hyphen: bool,
    /// Voice named by the last `\set associatedVoice`, not yet followed.
    switch: Option<String>,
    italic: bool,
    bold: bool,
    /// `\once \override` of the font for the next syllable: (italic, bold).
    once: (Option<bool>, Option<bool>),
}

impl LineState {
    /// Applies the settings before the next syllable; returns its index.
    fn next_word(&mut self, syls: &[Syl], mut next: usize) -> usize {
        while let Some(s) = syls.get(next) {
            match s {
                Syl::Word(_) => break,
                Syl::Stanza(n) => self.stanza = n.clone(),
                Syl::IgnoreMelismata(b) => self.ignore_melismata = *b,
                Syl::AssociatedVoice(n) => self.switch = Some(n.clone()),
                Syl::IncludeGraceNotes(b) => self.include_graces = *b,
                Syl::Font { .. } => self.font(s),
            }
            next += 1;
        }
        next
    }

    fn place(&mut self, ev: &mut Event, w: &Word, verse: u32) {
        let mut out = Vec::new();
        self.syllable(&mut out, w, verse);
        ev.lyrics.append(&mut out);
    }

    fn font(&mut self, s: &Syl) {
        if let Syl::Font { bold, on, once } = *s {
            match (bold, once) {
                (false, false) => self.italic = on,
                (true, false) => self.bold = on,
                (false, true) => self.once.0 = Some(on),
                (true, true) => self.once.1 = Some(on),
            }
        }
    }

    fn syllable(&mut self, out: &mut Vec<LyricSyl>, w: &Word, verse: u32) {
        let (once_italic, once_bold) = std::mem::take(&mut self.once);
        let italic = once_italic.unwrap_or(self.italic);
        let bold = once_bold.unwrap_or(self.bold);
        syllable(out, w, verse, self.prev_hyphen, &self.stanza, italic, bold);
        // A skip (`_`, `\skip`) keeps a hyphen running (`dar -- _ ling`).
        self.prev_hyphen = if w.text.is_some() {
            w.hyphen
        } else {
            self.prev_hyphen || w.hyphen
        };
    }
}

/// A note of a voice that a lyric line can reach.
pub struct Slot {
    pub onset: Q,
    /// Index into the voice's events.
    pub event: usize,
    /// A grace note: a syllable only with `includeGraceNotes`.
    pub grace: bool,
    /// Held by a melisma (`\melisma`, a slur, a tie, a manual beam): no syllable unless
    /// `ignoreMelismata` is set. `melisma` leaves grace notes and their slurs out;
    /// `melisma_graces` counts them, as with `includeGraceNotes`.
    pub melisma: bool,
    pub melisma_graces: bool,
}

/// Slurs, beams and ties that hold a melisma, followed note by note.
#[derive(Default)]
struct Busy {
    slur_depth: i32,
    beam_open: bool,
    tied_from_prev: bool,
}

impl Busy {
    /// Whether `ev` (a note) is held, then takes in its own spanners.
    fn note(&mut self, ev: &Event, tie_post: bool, grace_slurs: bool) -> bool {
        let tie_stop = self.tied_from_prev;
        // A grace note between tied notes is held by the tie and does not end it.
        if ev.grace.is_some() {
            self.tied_from_prev |= tie_post;
        } else {
            self.tied_from_prev = tie_post;
        }
        let busy = ev.melisma_busy;
        let held = (busy.manual && ev.melisma)
            || (busy.slur && self.slur_depth > 0)
            || (busy.beam && self.beam_open)
            || (busy.tie && tie_stop);
        // Only regular slurs count; the grace slur of an appoggiatura only with grace notes.
        let mut open = i32::from(ev.slur_open);
        let mut close = i32::from(ev.slur_close);
        if grace_slurs {
            open += i32::from(ev.grace_slur == Some(Side::Start));
            close += i32::from(ev.grace_slur == Some(Side::Stop));
        }
        self.slur_depth = (self.slur_depth + open - close).max(0);
        // A manual beam is a melisma only while automatic beaming is off.
        match ev.manual_beam {
            Some(Side::Start) => self.beam_open = !ev.auto_beam,
            Some(Side::Stop) => self.beam_open = false,
            None => {}
        }
        held
    }
}

/// The notes of a voice in order, with their melisma state. Rests, spacers and tie
/// continuations are none. `branches`: moments of `<< .. \\ .. >>` first branches, which
/// LilyPond engraves in a Voice context of its own, so the lyrics of this voice skip them.
pub fn slots(events: &[Event], branches: &[(Q, Q)]) -> Vec<Slot> {
    let mut out = Vec::new();
    let mut plain = Busy::default();
    let mut with_graces = Busy::default();
    for (k, ev) in events.iter().enumerate() {
        if ev.continuation
            || branches
                .iter()
                .any(|(s, e)| ev.onset >= *s && ev.onset < *e)
        {
            continue;
        }
        let grace = ev.grace.is_some();
        let EvKind::Note(heads) = &ev.kind else {
            // A tie into a rest or a spacer finds no note: the next note starts a syllable.
            if !grace && !ev.dur.is_zero() {
                plain.tied_from_prev = false;
                with_graces.tied_from_prev = false;
            }
            continue;
        };
        let tie_post = ev.tie_post || heads.iter().any(|h| h.tie_post);
        let melisma_graces = with_graces.note(ev, tie_post, true);
        let melisma = !grace && plain.note(ev, tie_post, false);
        out.push(Slot {
            onset: ev.onset,
            event: k,
            grace,
            melisma,
            melisma_graces,
        });
    }
    out
}

/// Places a lyric line on the notes of its voices: `voices[0]` is the voice it starts with,
/// each entry a voice id with its slots. `resolve` gives the voice id a `\set
/// associatedVoice` names. LilyPond reads a setting together with the syllable after it: a
/// change of `ignoreMelismata` decides from the following note on, and a change of voice
/// takes effect after that syllable, from the new voice's first note that starts later.
/// Returns (voice id, event index, syllable).
pub fn place_line(
    voices: &[(usize, Vec<Slot>)],
    resolve: &dyn Fn(&str) -> Option<usize>,
    syls: &[Syl],
    verse: u32,
    include_graces: bool,
) -> Vec<(usize, usize, LyricSyl)> {
    let mut out = Vec::new();
    let Some(mut cur) = voices.first() else {
        return out;
    };
    let mut next = 0;
    let mut pos = 0;
    let mut st = LineState {
        include_graces,
        ..LineState::default()
    };
    let mut placed = Vec::new();
    while let Some(slot) = cur.1.get(pos) {
        pos += 1;
        if slot.grace && !st.include_graces {
            continue;
        }
        let melisma = if st.include_graces {
            slot.melisma_graces
        } else {
            slot.melisma
        };
        if melisma && !st.ignore_melismata {
            continue;
        }
        next = st.next_word(syls, next);
        let Some(Syl::Word(w)) = syls.get(next) else {
            break;
        };
        next += 1;
        st.syllable(&mut placed, w, verse);
        out.extend(placed.drain(..).map(|l| (cur.0, slot.event, l)));
        if let Some(name) = st.switch.take() {
            let target = resolve(&name).and_then(|id| voices.iter().find(|v| v.0 == id));
            if let Some(t) = target.filter(|t| t.0 != cur.0) {
                cur = t;
                pos = cur
                    .1
                    .iter()
                    .position(|s| s.onset > slot.onset)
                    .unwrap_or(cur.1.len());
            }
        }
    }
    out
}

/// Lyrics without a voice to follow: each syllable goes to the note starting at its moment.
pub fn assign_timed(events: &mut [Event], syls: &[Syl], start: Q, verse: u32) -> R<()> {
    let mut t = start;
    let mut last = Q::new(1, 4)?;
    let mut st = LineState::default();
    for s in syls {
        let w = match s {
            Syl::Word(w) => w,
            Syl::Stanza(n) => {
                st.stanza = n.clone();
                continue;
            }
            Syl::Font { .. } => {
                st.font(s);
                continue;
            }
            Syl::IgnoreMelismata(_) | Syl::AssociatedVoice(_) | Syl::IncludeGraceNotes(_) => {
                continue
            }
        };
        let d = w.dur.unwrap_or(last);
        last = d;
        if let Some(ev) = events.iter_mut().find(|e| {
            e.onset == t
                && e.grace.is_none()
                && !e.continuation
                && matches!(e.kind, EvKind::Note(_))
        }) {
            st.place(ev, w, verse);
        }
        t = t.add(d)?;
    }
    Ok(())
}
