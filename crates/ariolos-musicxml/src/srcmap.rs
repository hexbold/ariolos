//! Source spans for the source map. The model carries only the offset of each event's head
//! token (from the parser); the token boundaries around it come from `ariolos-lex`, which
//! lexes exactly as the parser's lexer does. All offsets count code points.

use std::collections::HashMap;

use ariolos_lex::{Class, Kind, Mode, Start, Token};
use ariolos_score::model::{Bar, Item, Score, ScoreEntry, Top};
use ariolos_score::{NoteNames, TextBarMusic};
use serde_json::{json, Map, Value};

fn addr<T>(x: &T) -> usize {
    std::ptr::from_ref(x) as usize
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachAt {
    Event,
    Member,
    Chord,
}

fn post_command(text: &str) -> bool {
    matches!(
        text.trim_start_matches('\\'),
        "sustainOn"
            | "sustainOff"
            | "arpeggio"
            | "glissando"
            | "startTrillSpan"
            | "stopTrillSpan"
            | "fermata"
            | "trill"
            | "prall"
            | "mordent"
            | "turn"
            | "cresc"
            | "dim"
            | "decresc"
            | "breathe"
    )
}

/// Whether `t` is the backslash word `name` (given without its backslash).
fn is_command(t: &Token, name: &str) -> bool {
    t.kind == Kind::Command && t.name() == name
}

/// A `{` or `<<`, and their closers: the groups that nest.
fn opens(t: &Token) -> bool {
    matches!(t.kind, Kind::BraceOpen | Kind::SimOpen)
}

fn closes(t: &Token) -> bool {
    matches!(t.kind, Kind::BraceClose | Kind::SimClose)
}

/// The marks glued to a note name before its length.
fn is_pitch_mark(t: &Token) -> bool {
    matches!(t.kind, Kind::Octave | Kind::Accidental | Kind::OctaveCheck)
}

/// The `<` or `>` of a chord in note or chord music.
fn is_chord_angle(t: &Token, kind: Kind) -> bool {
    t.kind == kind && !matches!(t.mode, Mode::Drum | Mode::Figure)
}

pub struct Spans {
    toks: Vec<Token>,
    by_start: HashMap<usize, usize>,
    names: NoteNames,
}

impl Spans {
    pub fn new(text: &str, names: NoteNames) -> Spans {
        let toks = ariolos_lex::tokenize(text);
        let by_start = toks.iter().enumerate().map(|(i, t)| (t.start, i)).collect();
        Spans {
            toks,
            by_start,
            names,
        }
    }

    fn glued(&self, i: usize) -> Option<&Token> {
        self.toks.get(i).filter(|t| !t.space)
    }

    pub(crate) fn tokens(&self) -> &[Token] {
        &self.toks
    }

    /// Index of the token starting at `offset`.
    pub(crate) fn index_at(&self, offset: usize) -> Option<usize> {
        self.by_start.get(&offset).copied()
    }

    /// The head token at `offset` (note name with its octave marks, or the rest letter).
    pub fn token_span(&self, offset: usize) -> Option<(usize, usize)> {
        let &i = self.by_start.get(&offset)?;
        let t = &self.toks[i];
        match t.kind {
            Kind::Note if t.mode != Mode::Drum => {
                let mut end = t.end;
                if let Some(o) = self.glued(i + 1).filter(|o| o.kind == Kind::Octave) {
                    end = o.end;
                }
                Some((t.start, end))
            }
            Kind::Note | Kind::Rest => Some((t.start, t.end)),
            _ if is_command(t, "skip") => Some((t.start, t.end)),
            _ => None,
        }
    }

    /// The explicit duration written after the event (`4.`, `1*3`); for a chord the one
    /// after its closing `>`.
    pub fn dur_span(&self, offset: usize, chord: bool) -> Option<(usize, usize)> {
        let &start = self.by_start.get(&offset)?;
        let mut i = start + 1;
        if chord {
            let mut guard = 0;
            while i < self.toks.len() && !is_chord_angle(&self.toks[i], Kind::AngleClose) {
                if is_chord_angle(&self.toks[i], Kind::AngleOpen) || guard > 10_000 {
                    return None;
                }
                i += 1;
                guard += 1;
            }
            i += 1;
        } else {
            while self.glued(i).is_some_and(is_pitch_mark) {
                i += 1;
            }
        }
        // The length of `\skip` is its argument, spaced and read as a number.
        let skip = is_command(&self.toks[start], "skip");
        let t = self.toks.get(i).filter(|t| {
            (t.kind == Kind::Duration && (skip || !t.space)) || (skip && t.kind == Kind::Number)
        })?;
        let begin = t.start;
        let mut end = t.end;
        i += 1;
        while let Some(t) = self.glued(i) {
            if matches!(t.kind, Kind::Dot | Kind::Scale) {
                end = t.end;
                i += 1;
            } else {
                break;
            }
        }
        Some((begin, end))
    }

    /// Offsets for events the parser reports none for (`\\skip`, notes it kept verbatim):
    /// the first matching token after the previous anchored event of the same sequence.
    pub fn infer_anchors(
        &self,
        score: &Score,
        text_bars: &[TextBarMusic],
        anchors: &mut HashMap<usize, usize>,
    ) {
        let starts = self.assignment_starts();
        let score_start = self.score_start();
        for top in score.head.iter().chain(score.tail.iter()) {
            match top {
                Top::Assign(a) => {
                    let start = starts.get(a.name.as_str()).copied();
                    self.item(&a.value, start, anchors, 0);
                }
                Top::Expr(e) => {
                    self.item(&e.value, None, anchors, 0);
                }
                Top::Score(s) => {
                    let mut prev = score_start;
                    for e in &s.items {
                        if let ScoreEntry::Item(it) = e {
                            prev = self.item(it, prev, anchors, 0);
                        }
                    }
                }
                _ => {}
            }
        }
        for m in &score.measures {
            for (stream, bar) in &m.bars {
                if let Bar::Structured(b) = bar {
                    let name = format!("{stream}.{}", m.label);
                    let start = starts.get(name.as_str()).copied();
                    self.list(&b.items, start, anchors, 0);
                }
            }
        }
        for c in text_bars {
            if let Some(m) = score.measures.get(c.measure) {
                let name = format!("{}.{}", c.stream, m.label);
                let start = starts.get(name.as_str()).copied();
                self.list(&c.items, start, anchors, 0);
            }
        }
    }

    /// Offset of each top-level assignment's name (the last one of a name wins).
    fn assignment_starts(&self) -> HashMap<String, usize> {
        let mut out = HashMap::new();
        let mut depth = 0i64;
        for (i, t) in self.toks.iter().enumerate() {
            match t.kind {
                _ if opens(t) => depth += 1,
                _ if closes(t) => depth -= 1,
                Kind::Equals if depth == 0 && i > 0 => {
                    let mut k = i - 1;
                    let mut name = self.toks[k].text.clone();
                    while k > 0 && !self.toks[k].space {
                        k -= 1;
                        name.insert_str(0, &self.toks[k].text);
                    }
                    let name = crate::text::unquote(&name);
                    out.insert(name, self.toks[k].start);
                }
                _ => {}
            }
        }
        out
    }

    fn score_start(&self) -> Option<usize> {
        let mut depth = 0i64;
        for t in &self.toks {
            if opens(t) {
                depth += 1;
            } else if closes(t) {
                depth -= 1;
            } else if depth == 0 && is_command(t, "score") {
                return Some(t.start);
            }
        }
        None
    }

    /// Span of a directive (`\key c \major`, `\time 3/4`, `\clef bass`, `\tempo 4 = 96`)
    /// starting at `offset`.
    pub fn directive_span(&self, offset: usize) -> Option<(usize, usize)> {
        let &i = self.by_start.get(&offset)?;
        let t = &self.toks[i];
        let take = |n: usize| -> Option<(usize, usize)> {
            let last = self.toks.get(i + n)?;
            Some((t.start, last.end))
        };
        match t.text.as_str() {
            "\\key" => take(2),
            "\\time" | "\\transposition" => take(1),
            // An unquoted name runs to the next space, as the parser reads it (`G2`,
            // `treble_8`, `treble^8`).
            "\\clef" => {
                let name = self.toks.get(i + 1)?;
                let mut end = name.end;
                if name.kind == Kind::Word {
                    for x in self.toks[i + 2..].iter().take_while(|x| {
                        !x.space
                            && matches!(
                                x.kind,
                                Kind::Word
                                    | Kind::Number
                                    | Kind::Direction
                                    | Kind::Script
                                    | Kind::Slur
                                    | Kind::Bracket
                            )
                    }) {
                        end = x.end;
                    }
                }
                Some((t.start, end))
            }
            "\\tempo" => {
                // Text, length, `=` and the rate or range: `\tempo "Allegro" 4. = 60-72`.
                let mut j = i + 1;
                let mut end = t.end;
                while let Some(x) = self.toks.get(j) {
                    let part = match x.kind {
                        Kind::String
                        | Kind::Markup
                        | Kind::Duration
                        | Kind::Number
                        | Kind::Dot
                        | Kind::Equals => true,
                        Kind::Sign => x.text == "-",
                        _ => false,
                    };
                    if part && j < i + 9 {
                        end = x.end;
                        j += 1;
                    } else {
                        break;
                    }
                }
                Some((t.start, end))
            }
            _ => None,
        }
    }

    /// Post-event tokens after an event's head as `[kind, name, start, end]`: after a note or
    /// rest (`at` its head), after a chord member inside `< >`, or after a chord's `>`.
    pub fn attach(&self, at: usize, place: AttachAt) -> Vec<Value> {
        let mut out = Vec::new();
        let Some(&i) = self.by_start.get(&at) else {
            return out;
        };
        let mut j = i + 1;
        while self.glued(j).is_some_and(is_pitch_mark) {
            j += 1;
        }
        match place {
            AttachAt::Member => return self.posts(j, &mut out, true),
            AttachAt::Chord => {
                // The chord's own `>` (also a drum chord's), else nothing.
                let close = |t: &Token| t.kind == Kind::AngleClose && t.mode != Mode::Figure;
                let mut guard = 0;
                while j < self.toks.len() && !close(&self.toks[j]) && guard < 512 {
                    j += 1;
                    guard += 1;
                }
                if !self.toks.get(j).is_some_and(close) {
                    return out;
                }
                j += 1;
            }
            AttachAt::Event => {}
        }
        if is_command(&self.toks[i], "skip")
            && self
                .toks
                .get(j)
                .is_some_and(|t| matches!(t.kind, Kind::Duration | Kind::Number))
        {
            j += 1;
        }
        // The length, then a tremolo: `:` outside chord music and its digits.
        while let Some(t) = self.glued(j) {
            match t.kind {
                Kind::Duration | Kind::Dot | Kind::Scale => j += 1,
                Kind::Colon if t.mode != Mode::Chord => {
                    j += 1;
                    if self.glued(j).is_some_and(|n| n.kind == Kind::Number) {
                        j += 1;
                    }
                }
                _ => break,
            }
        }
        self.posts(j, &mut out, false)
    }

    fn posts(&self, mut j: usize, out: &mut Vec<Value>, in_chord: bool) -> Vec<Value> {
        let push = |out: &mut Vec<Value>, kind: &str, name: &str, t: &Token| {
            out.push(json!([kind, name, t.start, t.end]));
        };
        let limit = j + 64;
        while j < self.toks.len() && j < limit {
            let t = &self.toks[j];
            if in_chord
                && (t.kind == Kind::Note || (t.kind == Kind::AngleClose && t.mode != Mode::Figure))
            {
                break;
            }
            match t.kind {
                Kind::Direction => {
                    // `-\tag #'sym` before a tagged post-event.
                    if self.toks.get(j + 1).is_some_and(|u| u.text == "\\tag") {
                        j += 3;
                        continue;
                    }
                    if self.post_function(j + 1) {
                        self.finger(j + 1, out);
                        j += 3;
                        continue;
                    }
                    if let Some(u) = self.toks.get(j + 1) {
                        self.one_post(u, out, &push);
                    }
                    j += 2;
                    continue;
                }
                Kind::Tie | Kind::Slur | Kind::Bracket | Kind::StringNumber => {
                    self.one_post(t, out, &push)
                }
                Kind::Command
                    if t.is(Class::Dynamic)
                        || t.is(Class::Articulation)
                        || post_command(&t.text) =>
                {
                    self.one_post(t, out, &push)
                }
                Kind::Command if self.post_function(j) => {
                    self.finger(j, out);
                    j += 2;
                    continue;
                }
                _ => break,
            }
            j += 1;
        }
        std::mem::take(out)
    }

    /// Whether token `i` is a post-event function with its argument, read as the parser reads
    /// them (`post_function_at`): `\finger "4-5"`, `\finger 3`, `\rightHandFinger #2`.
    fn post_function(&self, i: usize) -> bool {
        let named = self
            .toks
            .get(i)
            .is_some_and(|t| matches!(t.text.as_str(), "\\finger" | "\\rightHandFinger"));
        named
            && self.toks.get(i + 1).is_some_and(|a| match a.kind {
                Kind::String | Kind::Markup | Kind::Scheme => true,
                // Digits with a glued dot or factor are a length, not a finger.
                Kind::Number => {
                    !a.text.bytes().all(|b| b.is_ascii_digit())
                        || self
                            .toks
                            .get(i + 2)
                            .is_none_or(|n| n.space || !matches!(n.kind, Kind::Dot | Kind::Scale))
                }
                _ => false,
            })
    }

    /// The record of the post-event function at `i`, spanning its two tokens: `\finger` writes
    /// a fingering; `\rightHandFinger` writes nothing.
    fn finger(&self, i: usize, out: &mut Vec<Value>) {
        let (t, arg) = (&self.toks[i], &self.toks[i + 1]);
        if t.text != "\\finger" {
            return;
        }
        if let Some(text) = crate::interp::finger_text(&format!("\\finger {}", arg.text)) {
            out.push(json!(["fingering", text, t.start, arg.end]));
        }
    }

    fn one_post(
        &self,
        t: &Token,
        out: &mut Vec<Value>,
        push: &impl Fn(&mut Vec<Value>, &str, &str, &Token),
    ) {
        match t.kind {
            Kind::Tie => push(out, "tie", "~", t),
            Kind::Slur if t.text.ends_with('(') => push(out, "slur", "start", t),
            Kind::Slur => push(out, "slur", "stop", t),
            // Digits after a direction: a fingering.
            Kind::Number => push(out, "fingering", &t.text, t),
            Kind::Script => {
                let name = match t.text.as_str() {
                    "." => "staccato",
                    ">" => "accent",
                    "-" => "tenuto",
                    "^" => "strong-accent",
                    "!" => "staccatissimo",
                    "_" => "detached-legato",
                    "+" => "stopped",
                    _ => return,
                };
                push(out, "artic", name, t);
            }
            Kind::Command => {
                let name = t.name();
                match name {
                    "<" | "cr" => push(out, "wedge", "crescendo", t),
                    ">" | "decr" => push(out, "wedge", "diminuendo", t),
                    // LilyPond reads the five end words as `\!`.
                    "!" | "endcr" | "enddecr" | "endcresc" | "enddim" | "enddecresc" => {
                        push(out, "wedge", "stop", t)
                    }
                    "cresc" | "decresc" | "dim" => push(out, "wedge", name, t),
                    "sustainOn" => push(out, "pedal", "start", t),
                    "sustainOff" => push(out, "pedal", "stop", t),
                    n if crate::posts::is_dynamic(n) => push(out, "dyn", n, t),
                    "trill" | "prall" | "mordent" | "turn" | "reverseturn" | "prallprall"
                    | "prallmordent" | "upprall" | "downprall" | "upmordent" | "downmordent"
                    | "lineprall" | "pralldown" | "prallup" => push(out, "ornament", name, t),
                    "fermata" | "shortfermata" | "longfermata" | "verylongfermata" => {
                        push(out, "other", name, t)
                    }
                    "staccato" => push(out, "artic", "staccato", t),
                    "accent" => push(out, "artic", "accent", t),
                    "tenuto" => push(out, "artic", "tenuto", t),
                    "marcato" => push(out, "artic", "strong-accent", t),
                    "staccatissimo" => push(out, "artic", "staccatissimo", t),
                    "portato" => push(out, "artic", "detached-legato", t),
                    "espressivo" => push(out, "artic", "espressivo", t),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn list(
        &self,
        items: &[Item],
        mut prev: Option<usize>,
        anchors: &mut HashMap<usize, usize>,
        depth: usize,
    ) -> Option<usize> {
        for it in items {
            prev = self.item(it, prev, anchors, depth + 1);
        }
        prev
    }

    /// The first token after `prev` (within a window) that satisfies `pred`.
    fn find_after(&self, prev: usize, pred: impl Fn(usize) -> bool) -> Option<usize> {
        let first = self.toks.partition_point(|t| t.start <= prev);
        (first..(first + 512).min(self.toks.len())).find(|i| pred(*i))
    }

    fn item(
        &self,
        it: &Item,
        prev: Option<usize>,
        anchors: &mut HashMap<usize, usize>,
        depth: usize,
    ) -> Option<usize> {
        if depth > 200 {
            return prev;
        }
        let a = |x: usize| anchors.get(&x).copied();
        match it {
            Item::Note(n) => a(addr(n)).or(prev),
            Item::Rest(r) => a(addr(r)).or(prev),
            Item::Mrest(s) => a(addr(s)).or(prev),
            Item::Chord(c) => a(addr(c))
                .or_else(|| c.notes.first().and_then(|n| a(addr(n))))
                .or_else(|| self.chord_mode_root(addr(c), prev, anchors))
                .or(prev),
            Item::Skip(s) => {
                if let Some(o) = a(addr(s)) {
                    return Some(o);
                }
                let p = prev?;
                let i = self.find_after(p, |i| is_command(&self.toks[i], "skip"))?;
                let o = self.toks[i].start;
                anchors.insert(addr(s), o);
                Some(o)
            }
            // `\chordmode { .. }` or `\figuremode { .. }` kept as text: its keyword, and the
            // cursor moves past its last token.
            Item::Verbatim(v) if v.kind == "chord" || v.kind == "figure" => {
                let p = prev?;
                let word = v.lily.split_whitespace().next()?;
                let i = self.find_after(p, |i| self.toks[i].text == word)?;
                anchors.insert(addr(v), self.toks[i].start);
                let start = Start {
                    mode: Mode::Block,
                    language: crate::chordmode::language(self.names),
                };
                let n = ariolos_lex::tokenize_in(&v.lily, start).len().max(1);
                self.toks.get(i + n - 1).map(|t| t.start)
            }
            Item::Verbatim(v) if v.kind == "other" => {
                let Some((name, marks)) = crate::interp::note_text_parts(&v.lily, self.names)
                else {
                    return prev;
                };
                let p = prev?;
                let i = self.find_after(p, |i| {
                    let t = &self.toks[i];
                    t.kind == Kind::Note
                        && t.text == name
                        && match self.glued(i + 1).filter(|o| o.kind == Kind::Octave) {
                            Some(o) => o.text == marks,
                            None => marks.is_empty(),
                        }
                })?;
                let o = self.toks[i].start;
                anchors.insert(addr(v), o);
                Some(o)
            }
            Item::Seq(g) | Item::Sim(g) => self.list(&g.items, prev, anchors, depth),
            Item::Tuplet(t) => self.list(&t.items, prev, anchors, depth),
            Item::Grace(g) => self.list(&g.items, prev, anchors, depth),
            Item::AfterGrace(ag) => {
                let p = self.item(&ag.main, prev, anchors, depth + 1);
                self.list(&ag.items, p, anchors, depth)
            }
            Item::Context(c) => self.item(&c.music, prev, anchors, depth + 1),
            Item::Repeat(r) => {
                let p = self.item(&r.music, prev, anchors, depth + 1);
                match &r.alternatives {
                    Some(alts) => self.list(alts, p, anchors, depth),
                    None => p,
                }
            }
            Item::Mode(m) => self.item(&m.music, prev, anchors, depth + 1),
            // References move the cursor past their own token.
            Item::BarRef(b) => {
                let word = format!("\\{}.{}", b.stream, b.label);
                self.skip_to(&word, prev)
            }
            Item::Ref(r) => {
                let word = format!("\\{}", r.name);
                self.skip_to(&word, prev)
            }
            Item::Clef(c) => self.directive(addr(c), "\\clef", prev, anchors),
            Item::Key(k) => self.directive(addr(k), "\\key", prev, anchors),
            Item::Time(t) => self.directive(addr(t), "\\time", prev, anchors),
            Item::Tempo(t) => self.directive(addr(t), "\\tempo", prev, anchors),
            Item::Transposition(t) => self.directive(addr(t), "\\transposition", prev, anchors),
            _ => prev,
        }
    }

    /// A chord the export parser read in chord mode has no offsets: its root is the next
    /// pitch that is no slash bass, no command argument and not inside `< >`, unless a `q`
    /// or a written chord comes first.
    fn chord_mode_root(
        &self,
        address: usize,
        prev: Option<usize>,
        anchors: &mut HashMap<usize, usize>,
    ) -> Option<usize> {
        let p = prev?;
        let i = self.find_after(p, |i| {
            let t = &self.toks[i];
            match t.kind {
                Kind::ChordRepeat => true,
                Kind::AngleOpen => is_chord_angle(t, Kind::AngleOpen),
                Kind::Note if t.mode != Mode::Drum => {
                    let back = |n: usize| i.checked_sub(n).map(|k| self.toks[k].text.as_str());
                    let slash = i.checked_sub(1).is_some_and(|k| {
                        let s = &self.toks[k];
                        s.kind == Kind::Sign && s.text.starts_with('/') && !t.space
                    });
                    let argument = matches!(
                        back(1),
                        Some("\\key" | "\\transpose" | "\\transposition" | "\\octaveCheck")
                    ) || back(2) == Some("\\transpose");
                    !slash && !argument
                }
                _ => false,
            }
        })?;
        let t = &self.toks[i];
        if t.kind != Kind::Note {
            return None;
        }
        anchors.insert(address, t.start);
        Some(t.start)
    }

    fn skip_to(&self, word: &str, prev: Option<usize>) -> Option<usize> {
        let p = prev?;
        match self.find_after(p, |i| self.toks[i].text == word) {
            Some(i) => Some(self.toks[i].start),
            None => prev,
        }
    }

    fn directive(
        &self,
        address: usize,
        word: &str,
        prev: Option<usize>,
        anchors: &mut HashMap<usize, usize>,
    ) -> Option<usize> {
        let p = prev?;
        let Some(i) = self.find_after(p, |i| self.toks[i].text == word) else {
            return prev;
        };
        let o = self.toks[i].start;
        anchors.insert(address, o);
        Some(o)
    }

    /// `\\header` field name -> span of its value token.
    pub fn header(&self) -> Value {
        let mut out = Map::new();
        let mut depth = 0usize;
        let mut i = 0;
        while i < self.toks.len() {
            let t = &self.toks[i];
            match t.kind {
                Kind::Command if t.name() == "header" => {
                    // Fields of this block.
                    let mut j = i + 1;
                    if self.toks.get(j).map(|x| x.kind) != Some(Kind::BraceOpen) {
                        i += 1;
                        continue;
                    }
                    j += 1;
                    let mut inner = 0usize;
                    while j < self.toks.len() {
                        let x = &self.toks[j];
                        match x.kind {
                            Kind::BraceOpen => inner += 1,
                            Kind::BraceClose if inner == 0 => break,
                            Kind::BraceClose => inner -= 1,
                            Kind::Word
                                if inner == 0
                                    && self.toks.get(j + 1).map(|e| e.kind)
                                        == Some(Kind::Equals) =>
                            {
                                if let Some(v) = self
                                    .toks
                                    .get(j + 2)
                                    .filter(|v| matches!(v.kind, Kind::String | Kind::Markup))
                                {
                                    out.insert(x.text.clone(), json!([v.start, v.end]));
                                }
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                    i = j;
                }
                Kind::BraceOpen => depth += 1,
                Kind::BraceClose => depth = depth.saturating_sub(1),
                _ => {}
            }
            i += 1;
        }
        let _ = depth;
        Value::Object(out)
    }
}
