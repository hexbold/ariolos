//! `\chordmode` / `\chords` and `\figuremode` / `\figures` music, which the model keeps as
//! text (verbatim kinds `chord` and `figure`). Each is rewritten as note-mode music (a chord
//! as its pitches, a figure group as a placeholder note) and read with the export parser, so
//! repeats, partials and bar checks mean what they mean anywhere else. The chord built from
//! each chord-mode chord and the figures of each group stay keyed by the parsed events.

use std::collections::HashMap;

use ariolos_lex::{Kind, Language, Mode, Start, Token};
use ariolos_score::model::{Bar, Chord, Item, Score, ScoreEntry, Top, Verbatim};
use ariolos_score::{NoteNames, TextBarMusic};

use crate::error::{ExportError, R};
use crate::figures::{self, Figure};
use crate::harmony::{ChordSpec, ChordWords, ModItem, Word};
use crate::interp::{spitch, step_index};
use crate::srcmap::Spans;
use crate::timeline::SPitch;

const VAR: &str = "ariolosModeMusic";
const MAX_DEPTH: usize = 200;
const MAX_FIGURES: usize = 64;

/// One rewritten chord or figure mode block.
pub struct ModeMusic {
    /// Figure mode (else chord mode).
    pub figure: bool,
    /// `\chords` or `\figures`: the block creates its own ChordNames or FiguredBass context.
    pub own_context: bool,
    score: Score,
}

impl ModeMusic {
    pub fn music(&self) -> Option<&Item> {
        self.score.head.iter().find_map(|t| match t {
            Top::Assign(a) if a.name == VAR => Some(&a.value),
            _ => None,
        })
    }
}

/// Every chord and figure mode block of a score.
#[derive(Default)]
pub struct Modes {
    /// By the address of the model's verbatim item.
    music: HashMap<usize, ModeMusic>,
    /// Chord-mode chords by the address of their chord item.
    pub chords: HashMap<usize, ChordSpec>,
    /// Figure groups by the address of their placeholder note.
    pub figures: HashMap<usize, Vec<Figure>>,
    /// Source offset (the chord's root, the group's `<`) of chord notes and placeholder notes.
    pub srcs: HashMap<usize, usize>,
}

impl Modes {
    pub fn get(&self, v: &Verbatim) -> Option<&ModeMusic> {
        self.music.get(&addr(v))
    }
}

fn addr<T>(x: &T) -> usize {
    std::ptr::from_ref(x) as usize
}

/// The lexer's note-name language for `names`.
pub(crate) fn language(names: NoteNames) -> Language {
    let name = match names {
        NoteNames::English => "english",
        NoteNames::Nederlands => "nederlands",
        NoteNames::Deutsch => "deutsch",
    };
    Language::named(name).unwrap_or(Language::DEFAULT)
}

/// The tokens of a kept chord or figure mode text, read with the note names of `names`.
fn tokens_of(lily: &str, names: NoteNames) -> Vec<Token> {
    let start = Start {
        mode: Mode::Block,
        language: language(names),
    };
    ariolos_lex::tokenize_in(lily, start)
}

/// Reads every chord and figure mode block. With `source`, events keep the source offset of
/// their tokens (the verbatim item's anchor names where its text starts).
pub fn read(
    score: &Score,
    text_bars: &[TextBarMusic],
    names: NoteNames,
    source: Option<(&Spans, &HashMap<usize, usize>)>,
) -> R<Modes> {
    let mut found = Found::default();
    for top in score.head.iter().chain(score.tail.iter()) {
        match top {
            Top::Assign(a) => collect(&a.value, &mut found, 0),
            Top::Expr(e) => collect(&e.value, &mut found, 0),
            Top::Score(s) => {
                for e in &s.items {
                    if let ScoreEntry::Item(it) = e {
                        collect(it, &mut found, 0);
                    }
                }
            }
            _ => {}
        }
    }
    for m in &score.measures {
        for bar in m.bars.values() {
            if let Bar::Structured(b) = bar {
                for it in &b.items {
                    collect(it, &mut found, 0);
                }
            }
        }
    }
    for c in text_bars {
        for it in &c.items {
            collect(it, &mut found, 0);
        }
    }
    let mut modes = Modes::default();
    let mut carried = HashMap::new();
    if let Some((spans, anchors)) = source {
        for c in found.chords {
            if let Some(spec) = parsed_chord(c, spans, anchors, names) {
                modes.chords.insert(addr(c), spec);
            }
        }
        let starts: Vec<usize> = found
            .verbatims
            .iter()
            .filter_map(|v| anchors.get(&addr(*v)).copied())
            .collect();
        carried = carried_durations(spans, &starts);
    }
    for v in found.verbatims {
        if modes.music.contains_key(&addr(v)) {
            continue;
        }
        let at = source.and_then(|(_, anchors)| anchors.get(&addr(v)).copied());
        let offsets = source
            .zip(at)
            .and_then(|((spans, _), at)| source_offsets(spans, at, &v.lily, names));
        let dur = at.and_then(|at| carried.get(&at)).map(String::as_str);
        let music = rewrite(v, names, offsets.as_deref(), dur, &mut modes)?;
        modes.music.insert(addr(v), music);
    }
    Ok(modes)
}

#[derive(Default)]
struct Found<'a> {
    verbatims: Vec<&'a Verbatim>,
    /// Chords whose notes have no source offsets (as the export parser reads chord mode).
    chords: Vec<&'a Chord>,
}

fn collect<'a>(it: &'a Item, out: &mut Found<'a>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let d = depth + 1;
    match it {
        Item::Verbatim(v) if v.kind == "chord" || v.kind == "figure" => out.verbatims.push(v),
        Item::Chord(c) => out.chords.push(c),
        Item::Seq(g) | Item::Sim(g) => g.items.iter().for_each(|x| collect(x, out, d)),
        Item::Tuplet(t) => t.items.iter().for_each(|x| collect(x, out, d)),
        Item::Grace(g) => g.items.iter().for_each(|x| collect(x, out, d)),
        Item::AfterGrace(a) => {
            collect(&a.main, out, d);
            a.items.iter().for_each(|x| collect(x, out, d));
        }
        Item::Context(c) => collect(&c.music, out, d),
        Item::Repeat(r) => {
            collect(&r.music, out, d);
            for x in r.alternatives.iter().flatten() {
                collect(x, out, d);
            }
        }
        Item::Mode(m) => collect(&m.music, out, d),
        Item::Lyricsto(l) => collect(&l.music, out, d),
        Item::Addlyrics(a) => collect(&a.music, out, d),
        _ => {}
    }
}

/// A chord the export parser read in chord mode: the chord its root token and modifiers in
/// the source enter, when that is exactly the chord's notes.
fn parsed_chord(
    c: &Chord,
    spans: &Spans,
    anchors: &HashMap<usize, usize>,
    names: NoteNames,
) -> Option<ChordSpec> {
    if c.notes.iter().any(|n| anchors.contains_key(&addr(n))) {
        return None;
    }
    let at = *anchors.get(&addr(c))?;
    let toks = spans.tokens();
    let i = spans.index_at(at)?;
    if toks.get(i)?.kind != Kind::Note {
        return None;
    }
    let (spec, _, _) = chord_at(toks, i, names).ok()?;
    let notes: Option<Vec<SPitch>> = c
        .notes
        .iter()
        .map(|n| n.pitch.as_ref().map(spitch))
        .collect();
    let mut notes = notes?;
    notes.sort_by_key(|p| (p.height(), p.diatonic()));
    (notes == spec.pitches).then_some(spec)
}

/// Source offset of each token of the verbatim text, when the source tokens from `at` are
/// the same (comments may be spelled differently).
fn source_offsets(spans: &Spans, at: usize, lily: &str, names: NoteNames) -> Option<Vec<usize>> {
    let toks = tokens_of(lily, names);
    let first = spans.index_at(at)?;
    let src = spans.tokens().get(first..first + toks.len())?;
    let same = toks
        .iter()
        .zip(src)
        .all(|(a, b)| a.text == b.text || (a.kind.is_comment() && b.kind.is_comment()));
    same.then(|| src.iter().map(|t| t.start).collect())
}

/// Whether the length written after `t` becomes the default for music without one (the
/// parser's rule: a note, rest, chord or drum hit; not `\skip`, `\partial` or `\tempo`, and
/// not a figure group).
fn owns_length(t: &Token) -> bool {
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

/// The duration LilyPond carries into music without one (the last duration written after a
/// note, rest or chord before it in the source), as its text, at each of the source offsets
/// `starts`. One pass over the tokens.
fn carried_durations(spans: &Spans, starts: &[usize]) -> HashMap<usize, String> {
    let toks = spans.tokens();
    let mut wanted: Vec<(usize, usize)> = starts
        .iter()
        .filter_map(|&at| Some((spans.index_at(at)?, at)))
        .collect();
    wanted.sort_unstable();
    let mut out = HashMap::new();
    let mut current: Option<(usize, usize)> = None;
    let mut next = wanted.iter().peekable();
    for (k, t) in toks.iter().enumerate() {
        while let Some(&&(i, at)) = next.peek() {
            if i > k {
                break;
            }
            if let Some((a, b)) = current {
                let text: String = toks[a..b].iter().map(|x| x.text.as_str()).collect();
                out.insert(at, text);
            }
            next.next();
        }
        if next.peek().is_none() {
            break;
        }
        let written = t.kind == Kind::Duration
            && !matches!(t.mode, Mode::Figure | Mode::Lyric)
            && k > 0
            && owns_length(&toks[k - 1]);
        if !written {
            continue;
        }
        let mut end = k + 1;
        while toks
            .get(end)
            .is_some_and(|x| !x.space && matches!(x.kind, Kind::Dot | Kind::Scale))
        {
            end += 1;
        }
        current = Some((k, end));
    }
    out
}

/// Note-mode text under construction, counting code points (the parser's offsets).
struct Text {
    s: String,
    chars: usize,
}

impl Text {
    fn push(&mut self, x: &str) {
        self.s.push_str(x);
        self.chars += x.chars().count();
    }
}

/// A rewritten chord or figure group: its range in the note-mode text and its data.
struct Group {
    range: (usize, usize),
    src: Option<usize>,
    chord: Option<ChordSpec>,
    figures: Vec<Figure>,
}

fn unreadable() -> ExportError {
    ExportError::unsupported("unreadable chord or figure mode music")
}

/// English absolute spelling of a pitch (`bf,`, `cs''`).
fn english(p: SPitch) -> String {
    const STEPS: [&str; 7] = ["c", "d", "e", "f", "g", "a", "b"];
    let suffix = match p.alter {
        -4 => "ff",
        -3 => "tqf",
        -2 => "f",
        -1 => "qf",
        1 => "qs",
        2 => "s",
        3 => "tqs",
        4 => "ss",
        _ => "",
    };
    let marks = i32::from(p.octave) - 3;
    let octave = if marks >= 0 {
        "'".repeat(marks as usize)
    } else {
        ",".repeat(marks.unsigned_abs() as usize)
    };
    format!("{}{suffix}{octave}", STEPS[usize::from(p.step % 7)])
}

fn pitch_class(t: &Token, names: NoteNames) -> R<(u8, i8)> {
    let (step, alter) = names.pitch(&t.text).ok_or_else(unreadable)?;
    Ok((step_index(step), alter))
}

fn octave_marks(t: &Token) -> i8 {
    let up = t.text.chars().filter(|c| *c == '\'').count();
    let down = t.text.chars().filter(|c| *c == ',').count();
    (up.min(30) as i8) - (down.min(30) as i8)
}

/// Commands whose pitch arguments are pitches, not chords.
fn takes_pitch(toks: &[Token], j: usize) -> bool {
    let prev = |k: usize| toks[..k].iter().rposition(|t| !t.kind.is_comment());
    let Some(p) = prev(j) else {
        return false;
    };
    let one = [
        "\\key",
        "\\transposition",
        "\\transpose",
        "\\octaveCheck",
        "\\relative",
        "\\fixed",
    ];
    if one.contains(&toks[p].text.as_str()) {
        return true;
    }
    toks[p].kind == Kind::Note && prev(p).is_some_and(|q| toks[q].text == "\\transpose")
}

/// Reads one chord-mode chord starting at its root token `j`; returns the index after it.
fn chord_at(toks: &[Token], j: usize, names: NoteNames) -> R<(ChordSpec, String, usize)> {
    let glued = |k: usize| toks.get(k).filter(|t| !t.space);
    let (step, alter) = pitch_class(&toks[j], names)?;
    let mut octave: i8 = 3;
    let mut k = j + 1;
    if let Some(t) = glued(k).filter(|t| t.kind == Kind::Octave) {
        octave += octave_marks(t);
        k += 1;
    }
    let mut dur = String::new();
    while let Some(t) =
        glued(k).filter(|t| matches!(t.kind, Kind::Duration | Kind::Dot | Kind::Scale))
    {
        dur.push_str(&t.text);
        k += 1;
    }
    let (w, k) = modifiers(toks, k, names)?;
    // Chord mode reads the root an octave higher: `c` is middle C.
    let root = SPitch {
        step,
        alter,
        octave: octave.saturating_add(1),
    };
    if !(-1..=9).contains(&root.octave) {
        return Err(ExportError::unsupported("chord pitch out of range"));
    }
    let spec = ChordSpec::build(root, &w)?;
    let notes: Vec<String> = spec.pitches.iter().map(|p| english(*p)).collect();
    let text = format!("<{}>{dur}", notes.join(" "));
    Ok((spec, text, k))
}

/// A chord-mode modifier token.
#[derive(Clone, Copy)]
enum Mod {
    Colon,
    Caret,
    /// `/p` (false) or `/+p` (true) and the pitch class.
    Slash(bool, (u8, i8)),
    Word(Word),
    Step(u32),
    Plus,
    Minus,
    Dot,
}

/// Most modifier tokens one chord may take.
const MAX_MODS: usize = 64;

/// The modifiers after a chord-mode root and duration at `k`, as LilyPond 2.26 reads them:
/// they start with `:`, `^`, `/` or `/+`; whitespace and comments do not end them
/// (`c1:m7 9` adds a ninth); then `:` and its words and steps (a dot only between two
/// steps), `^` and removed steps, `/p` and `/+p`, in this order and once each. Any other
/// order is a LilyPond syntax error and unreadable here. Returns the index after them.
fn modifiers(toks: &[Token], mut k: usize, names: NoteNames) -> R<(ChordWords, usize)> {
    let comment = |t: &Token| t.kind.is_comment();
    let mut mods: Vec<Mod> = Vec::new();
    loop {
        let mut j = k;
        while toks.get(j).is_some_and(comment) {
            j += 1;
        }
        let Some(t) = toks.get(j) else {
            break;
        };
        let text = t.text.as_str();
        let m = match t.kind {
            Kind::Colon => Mod::Colon,
            Kind::Sign if text == "^" => Mod::Caret,
            Kind::Sign if text == "/" || text == "/+" => {
                j += 1;
                while toks.get(j).is_some_and(comment) {
                    j += 1;
                }
                let p = toks
                    .get(j)
                    .filter(|p| p.kind == Kind::Note)
                    .ok_or_else(unreadable)?;
                let class = pitch_class(p, names)?;
                if toks
                    .get(j + 1)
                    .is_some_and(|o| !o.space && o.kind == Kind::Octave)
                {
                    j += 1;
                }
                Mod::Slash(text == "/+", class)
            }
            _ if mods.is_empty() => break,
            // A modifier word; a note name or any other word ends the modifiers.
            Kind::Word | Kind::Note => match Word::parse(text) {
                Some(w) => Mod::Word(w),
                None => break,
            },
            Kind::Number if text.bytes().all(|b| b.is_ascii_digit()) => {
                Mod::Step(step_number(text)?)
            }
            Kind::Dot => Mod::Dot,
            Kind::Sign if text == "+" => Mod::Plus,
            Kind::Sign if text == "-" => Mod::Minus,
            _ => break,
        };
        mods.push(m);
        if mods.len() > MAX_MODS {
            return Err(ExportError::limit("too many chord modifiers"));
        }
        k = j + 1;
    }
    let w = words(&mods).ok_or_else(unreadable)?;
    Ok((w, k))
}

fn step_number(digits: &str) -> R<u32> {
    if digits.is_empty() || digits.len() > 3 {
        return Err(unreadable());
    }
    digits.parse().map_err(|_| unreadable())
}

/// The modifier tokens in LilyPond's order, or `None`.
fn words(mods: &[Mod]) -> Option<ChordWords> {
    let mut w = ChordWords::default();
    let at = |i: usize| mods.get(i).copied();
    let is_step = |i: usize| matches!(at(i), Some(Mod::Step(_)));
    // A step number and its alteration.
    let step = |i: &mut usize| -> Option<(u32, i32)> {
        let Mod::Step(n) = at(*i)? else {
            return None;
        };
        *i += 1;
        let alter = match at(*i) {
            Some(Mod::Plus) => 1,
            Some(Mod::Minus) => -1,
            _ => return Some((n, 0)),
        };
        *i += 1;
        Some((n, alter))
    };
    let mut i = 0;
    if matches!(at(i), Some(Mod::Colon)) {
        i += 1;
        w.colon = true;
        let mut after_step = false;
        loop {
            match at(i) {
                Some(Mod::Step(_)) => {
                    let (n, alter) = step(&mut i)?;
                    w.items.push(ModItem::Step(n, alter));
                    after_step = true;
                }
                Some(Mod::Word(x)) => {
                    i += 1;
                    w.items.push(ModItem::Word(x));
                    after_step = false;
                }
                Some(Mod::Dot) if after_step && is_step(i + 1) => i += 1,
                _ => break,
            }
        }
    }
    if matches!(at(i), Some(Mod::Caret)) {
        i += 1;
        while is_step(i) {
            let (n, _) = step(&mut i)?;
            w.removals.push(n);
            if matches!(at(i), Some(Mod::Dot)) && is_step(i + 1) {
                i += 1;
            }
        }
    }
    if let Some(Mod::Slash(false, p)) = at(i) {
        i += 1;
        w.inversion = Some(p);
    }
    if let Some(Mod::Slash(true, p)) = at(i) {
        i += 1;
        w.bass = Some(p);
    }
    (i == mods.len()).then_some(w)
}

/// `carried`: the duration text in effect where the block starts in the source.
fn rewrite(
    v: &Verbatim,
    names: NoteNames,
    offsets: Option<&[usize]>,
    carried: Option<&str>,
    modes: &mut Modes,
) -> R<ModeMusic> {
    let figure = v.kind == "figure";
    let toks = tokens_of(&v.lily, names);
    let Some(head) = toks.first() else {
        return Err(unreadable());
    };
    let own_context = matches!(head.text.as_str(), "\\chords" | "\\figures");
    let mut out = Text {
        s: String::new(),
        chars: 0,
    };
    out.push("\\language \"english\"\n");
    if let Some(d) = carried {
        // The parser carries a duration from one expression into the next.
        out.push(&format!("{VAR}Duration = {{ c{d} }}\n"));
    }
    out.push(&format!("{VAR} ="));
    let mut groups: Vec<Group> = Vec::new();
    let mut after_line_comment = false;
    let mut j = 1;
    while j < toks.len() {
        let t = &toks[j];
        if after_line_comment || t.nl {
            out.push("\n");
        } else if t.space || j == 1 {
            out.push(" ");
        }
        after_line_comment = t.kind == Kind::LineComment;
        let start = out.chars;
        let src = offsets.and_then(|o| o.get(j).copied());
        if !figure && t.kind == Kind::Note && !takes_pitch(&toks, j) {
            let (spec, text, next) = chord_at(&toks, j, names)?;
            out.push(&text);
            groups.push(Group {
                range: (start, out.chars),
                src,
                chord: Some(spec),
                figures: Vec::new(),
            });
            j = next;
            continue;
        }
        if t.kind == Kind::Note {
            // A command's pitch argument, respelled in English.
            let (step, alter) = pitch_class(t, names)?;
            let name = english(SPitch {
                step,
                alter,
                octave: 3,
            });
            out.push(&name);
            j += 1;
            continue;
        }
        if figure && t.kind == Kind::AngleOpen && t.mode == Mode::Figure {
            let close = toks[j..]
                .iter()
                .position(|x| x.kind == Kind::AngleClose)
                .map(|k| j + k)
                .ok_or_else(unreadable)?;
            let figs = figures::parse_group(&toks[j + 1..close]).ok_or_else(unreadable)?;
            if figs.len() > MAX_FIGURES {
                return Err(ExportError::limit("too many figures in a group"));
            }
            out.push("c'");
            groups.push(Group {
                range: (start, out.chars),
                src,
                chord: None,
                figures: figs,
            });
            j = close + 1;
            continue;
        }
        out.push(&t.text);
        j += 1;
    }
    out.push("\n");
    let parsed = ariolos_score::parse_export(&out.s).map_err(|_| unreadable())?;
    let score = parsed.parsed.score;
    let mut placed = vec![false; groups.len()];
    for (pointer, offset) in &parsed.parsed.positions {
        let Some(g) = groups
            .iter()
            .position(|g| g.range.0 <= *offset && *offset < g.range.1)
        else {
            continue;
        };
        let segs: Vec<&str> = pointer.split('/').skip(1).collect();
        let Some(target) = crate::navigate(&score, &[], &segs) else {
            continue;
        };
        let group = &groups[g];
        let member = segs.len() >= 2 && segs[segs.len() - 2] == "notes";
        if let Some(spec) = &group.chord {
            if !member {
                modes.chords.insert(target, spec.clone());
                placed[g] = true;
            }
        } else {
            modes.figures.insert(target, group.figures.clone());
            placed[g] = true;
        }
        if let Some(o) = group.src {
            modes.srcs.insert(target, o);
        }
    }
    if placed.iter().any(|p| !p) {
        return Err(unreadable());
    }
    Ok(ModeMusic {
        figure,
        own_context,
        score,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_lily(lily: &str) -> (Modes, Score) {
        // The editor's parse keeps chord and figure mode music as text.
        let source = format!("\\language \"english\"\nx = {lily}\n");
        let score = ariolos_score::parse_detailed(&source).unwrap().score;
        let modes = read(&score, &[], NoteNames::English, None).unwrap();
        (modes, score)
    }

    #[test]
    fn chords_become_pitches_with_their_names() {
        let (modes, score) =
            read_lily("\\chordmode { c1:m7 f,2:7 \\repeat volta 2 { g1/b } r4 s4 }");
        let Top::Assign(a) = &score.head[0] else {
            panic!()
        };
        let Item::Verbatim(v) = &a.value else {
            panic!()
        };
        let m = modes.get(v).unwrap();
        assert!(!m.figure && !m.own_context);
        let Some(Item::Seq(g)) = m.music() else {
            panic!()
        };
        let Item::Chord(c) = &g.items[0] else {
            panic!()
        };
        assert_eq!(c.notes.len(), 4);
        assert_eq!(modes.chords.len(), 3);
        let spec = &modes.chords[&addr(c)];
        assert_eq!((spec.root.step, spec.root.octave), (0, 4));
        let Item::Chord(f) = &g.items[1] else {
            panic!()
        };
        assert_eq!(modes.chords[&addr(f)].root.octave, 3);
        assert!(matches!(g.items[2], Item::Repeat(_)));
        assert!(matches!(g.items[3], Item::Rest(_)));
    }

    #[test]
    fn figure_groups_become_placeholder_notes() {
        let (modes, _) = read_lily("\\figures { s4 <6 4>4 <_+>8 <7->8 }");
        assert_eq!(modes.figures.len(), 3);
        let mut numbers: Vec<Vec<Option<u32>>> = modes
            .figures
            .values()
            .map(|g| g.iter().map(|f| f.number).collect())
            .collect();
        numbers.sort();
        assert_eq!(
            numbers,
            vec![vec![None], vec![Some(6), Some(4)], vec![Some(7)]]
        );
    }

    /// The chord-mode chord of `lily` (the only one), or `None` when it is unreadable.
    fn one_chord(lily: &str) -> Option<Vec<String>> {
        let source = format!("\\language \"english\"\nx = \\chordmode {{ {lily} }}\n");
        let score = ariolos_score::parse_detailed(&source).unwrap().score;
        let modes = read(&score, &[], NoteNames::English, None).ok()?;
        assert_eq!(modes.chords.len(), 1);
        let spec = modes.chords.values().next()?;
        Some(spec.pitches.iter().map(|p| english(*p)).collect())
    }

    /// Modifiers as LilyPond 2.26 reads them (`\displayLilyMusic`): whitespace and comments
    /// do not end them, and an order its grammar refuses is unreadable.
    #[test]
    fn modifiers_follow_lilypond() {
        let spelled = |lily: &str| one_chord(lily).map(|p| p.join(" "));
        assert_eq!(spelled("c1:m7 9").as_deref(), Some("c' ef' g' bf' d''"));
        assert_eq!(
            spelled("c1:m7 %{ x %} 9").as_deref(),
            Some("c' ef' g' bf' d''")
        );
        assert_eq!(spelled("c1:7 m").as_deref(), Some("c' ef' g' bf'"));
        assert_eq!(spelled("c1:7 9 -").as_deref(), Some("c' e' g' bf' df''"));
        assert_eq!(spelled("c1:7 +").as_deref(), Some("c' e' g' b'"));
        assert_eq!(spelled("c1 ^5").as_deref(), Some("c' e'"));
        assert_eq!(spelled("c1:7 /g").as_deref(), Some("g bf c' e'"));
        assert_eq!(spelled("c1:7/g/+e").as_deref(), Some("e g bf c' e'"));
        for refused in [
            "c1:m.7", "c1:7.m", "c1:dim.7", "c1:m7:9", "c1/g:9", "c1:7..9", "c1:.7", "c1:7.",
            "c1:7^5.", "c1:7^5^3", "c1:7/g/e", "c1:7/g^5", "c1:7-.",
        ] {
            assert_eq!(spelled(refused), None, "{refused}");
        }
    }

    /// Chords with the pitches LilyPond 2.26 gives them (`\displayLilyMusic`), lowest first.
    #[test]
    fn chords_sound_as_the_input_language_defines() {
        let table = [
            ("c1", "c' e' g'"),
            ("c1:m", "c' ef' g'"),
            ("c1:aug", "c' e' gs'"),
            ("c1:dim", "c' ef' gf'"),
            ("c1:maj", "c' e' g' b'"),
            ("c1:sus", "c' f' g'"),
            ("c1:sus2", "c' d' g'"),
            ("c1:sus4", "c' f' g'"),
            ("c1:5", "c' g'"),
            ("c1:5.3", "c' e' g'"),
            ("c1:5.3-", "c' ef' g'"),
            ("c1:1", "c'"),
            ("c1:2", "c' d'"),
            ("c1:3", "c' e'"),
            ("c1:4", "c' e' f'"),
            ("c1:6", "c' e' g' a'"),
            ("c1:7", "c' e' g' bf'"),
            ("c1:8", "c' e' g' bf' c''"),
            ("c1:9", "c' e' g' bf' d''"),
            ("c1:10", "c' e' g' bf' d'' e''"),
            ("c1:11", "c' e' g' bf' d'' f''"),
            ("c1:12", "c' e' g' bf' d'' g''"),
            ("c1:13", "c' e' g' bf' d'' a''"),
            ("c1:14", "c' e' g' bf' d'' a''"),
            ("c1:m7", "c' ef' g' bf'"),
            ("c1:maj7", "c' e' g' b'"),
            ("c1:dim7", "c' ef' gf' bff'"),
            ("c1:aug7", "c' e' gs' bf'"),
            ("c1:m9", "c' ef' g' bf' d''"),
            ("c1:maj9", "c' e' g' b' d''"),
            ("c1:m11", "c' ef' g' bf' d'' f''"),
            ("c1:maj11", "c' e' g' b' d'' f''"),
            ("c1:m13", "c' ef' g' bf' d'' f'' a''"),
            ("c1:maj13", "c' e' g' b' d'' a''"),
            ("c1:13.11", "c' e' g' bf' d'' f'' a''"),
            ("c1:m6", "c' ef' g' a'"),
            ("c1:dim9", "c' ef' gf' bff' d''"),
            ("c1:aug9", "c' e' gs' bf' d''"),
            ("c1:7+", "c' e' g' b'"),
            ("c1:5+.3-", "c' ef' gs'"),
            ("c1:3-.5-.7-", "c' ef' gf' bff'"),
            ("c1:3.5.6", "c' e' g' a'"),
            ("c1:3.7.8", "c' e' bf' c''"),
            ("c1:3.6.13", "c' e' a' a''"),
            ("c1:3.5.15", "c' e' g' c'''"),
            ("c1:7.9-", "c' e' g' bf' df''"),
            ("c1:7.9+", "c' e' g' bf' ds''"),
            ("c1:7.11+", "c' e' g' bf' fs''"),
            ("c1:9.11", "c' e' g' bf' d'' f''"),
            ("c1:11.9-", "c' e' g' bf' df'' f''"),
            ("c1:13.9-", "c' e' g' bf' df'' a''"),
            ("c1:7.4", "c' e' f' g' bf'"),
            ("c1:m7.5-", "c' ef' gf' bf'"),
            ("c1:m7+", "c' ef' g' b'"),
            ("c1:11+", "c' e' g' bf' d'' fs''"),
            ("c1:11-", "c' e' g' bf' d'' ff''"),
            ("c1:13-", "c' e' g' bf' d'' af''"),
            ("c1:7.13", "c' e' g' bf' a''"),
            ("c1:6.9", "c' e' g' a' d''"),
            ("c1^3", "c' g'"),
            ("c1:7^5", "c' e' bf'"),
            ("c1:9^3", "c' g' bf' d''"),
            ("c1:9^3.5", "c' bf' d''"),
            ("c1:13.11^3.7", "c' g' d'' f'' a''"),
            ("c1:13^9", "c' e' g' bf' a''"),
            ("c1:11^3", "c' g' bf' d'' f''"),
            ("c1:m11^9", "c' ef' g' bf' f''"),
            ("c1:sus2.4", "c' d' f' g'"),
            ("c1:sus4.7", "c' f' g' bf'"),
            ("c1:sus7", "c' f' g' bf'"),
            ("c1:sus2^5", "c' d'"),
            ("c1:3.5.5-.5+", "c' e' gs'"),
            ("c1/e", "e g c'"),
            ("c1/g", "g c' e'"),
            ("c1/c", "c e' g'"),
            ("c1:7/e", "e g bf c'"),
            ("c1:7/g", "g bf c' e'"),
            ("c1:7/bf", "bf c' e' g'"),
            ("c1:9/g", "g bf c' e' d''"),
            ("c1:9/d", "d c' e' g' bf'"),
            ("c1:13/a", "a c' e' g' bf' d''"),
            ("c1:m7/ef", "ef g bf c'"),
            ("c1/d", "d c' e' g'"),
            ("c1/f", "f c' e' g'"),
            ("c1/b", "b c' e' g'"),
            ("c1/+e", "e c' e' g'"),
            ("c1/+c", "c c' e' g'"),
            ("c1:7/g/+e", "e g bf c' e'"),
            ("c1/d/+e", "d c' e' g'"),
            ("c1:maj9/+d", "d c' e' g' b' d''"),
            ("c1:6/a", "a c' e' g'"),
            ("c1:sus4/f", "f g c'"),
            ("bf1:7/d", "d' f' af' bf'"),
            ("fs1:m7/a", "a cs' e' fs'"),
            ("ef1:maj7/bf", "bf d' ef' g'"),
            ("g,1:9/b", "b, d f g a'"),
            ("a1:m/c", "c' e' a'"),
            ("d1:13/fs", "fs a c' d' e'' b''"),
            ("f1/f", "f a' c''"),
            ("b1:dim7/af", "af' b' d'' f''"),
            ("cf1:7/ef", "ef gf bff cf'"),
            ("gs1:m/ds", "ds' gs' b'"),
            ("c1:15", "c' e' g' bf' d'' a''"),
            ("c1:14-", "c' e' g' bf' d'' a''"),
            ("c1:7.3-", "c' ef' g' bf'"),
            ("c1:m7.9.11", "c' ef' g' bf' d'' f''"),
            ("c1:maj7.9+", "c' e' g' b' ds''"),
            ("c1:dim7/gf", "gf bff c' ef'"),
            ("c1:aug/gs", "gs c' e'"),
            ("e1:m9/g", "g b d' e' fs''"),
            ("c1:11/f", "f c' e' g' bf' d''"),
            ("c1:13.11/f", "f a c' e' g' bf' d''"),
            ("c1:9/bf", "bf c' e' g' d''"),
            ("df1:maj7/c", "c' df' f' af'"),
            ("c1:m7.5-/gf", "gf bf c' ef'"),
        ];
        let mut wrong = Vec::new();
        for (lily, pitches) in table {
            let ours = one_chord(lily).map(|p| p.join(" "));
            if ours.as_deref() != Some(pitches) {
                wrong.push(format!("{lily}: {ours:?}, not {pitches}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn key_arguments_stay_pitches() {
        let (modes, _) = read_lily("\\chordmode { \\key bf \\major bf1:maj7 }");
        assert_eq!(modes.chords.len(), 1);
    }
}
