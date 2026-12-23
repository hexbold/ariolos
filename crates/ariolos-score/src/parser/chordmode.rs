//! Export mode: `\chordmode` / `\chords` music read as the note chords LilyPond makes of it
//! (Notation Reference 2.7.1 "Chord mode"; details checked against LilyPond 2.26's output).
//!
//! A chord is its root (written an octave above note mode: `c` is C4) and a modifier string:
//! `:` and an optional quality (`m`, `min`, `dim`, `aug`, `maj`, `sus`), the extent (thirds
//! are stacked up to it; the seventh is minor), added steps (`.9-`), removed steps (`^3.5`)
//! and a bass (`/e` turns a chord tone into the bass, `/+e` adds one). A note chord
//! (`<c' e' g'>`) keeps its written pitches; `q` repeats the last chord of either kind.

use ariolos_lex::Kind;

use super::text::{is_digits, is_pitch_head};
use super::{Ctx, Parser, RawPitch, R};
use crate::model::*;

/// Semitones of the major scale's degrees above its first note.
const MAJOR: [i64; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The highest step number a modifier may name (four octaves above the root).
const MAX_STEP: i64 = 29;

/// A chord step above C: its number (1 = root, 3 = third, ...) and its alteration in
/// semitones. An unaltered seventh is minor, in every octave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Member {
    number: i64,
    alter: i64,
}

impl Member {
    fn octave(self) -> i64 {
        (self.number - 1) / 7
    }

    fn degree(self) -> i64 {
        (self.number - 1) % 7
    }

    fn semitones(self) -> i64 {
        self.octave() * 12 + MAJOR[self.degree() as usize] + self.alter
            - i64::from(self.degree() == 6)
    }
}

/// What a modifier string asks for.
#[derive(Debug, Default)]
struct Spec {
    lead: Option<Quality>,
    extent: Option<(i64, i64)>,
    /// Added steps and later qualities, in order.
    additions: Vec<Addition>,
    removals: Vec<i64>,
    slash: Option<(Slash, RawPitch)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quality {
    Minor,
    Diminished,
    Augmented,
    Major7,
    Suspended,
}

#[derive(Debug, Clone, Copy)]
enum Addition {
    Step(i64, i64),
    Quality(Quality),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slash {
    /// `/p`: the chord tone `p` goes to the bottom (an added bass if the chord lacks it).
    Inversion,
    /// `/+p`: `p` is added below the chord.
    Bass,
}

fn quality(word: &str) -> Option<Quality> {
    Some(match word {
        "m" | "min" => Quality::Minor,
        "dim" => Quality::Diminished,
        "aug" => Quality::Augmented,
        "maj" => Quality::Major7,
        "sus" => Quality::Suspended,
        _ => return None,
    })
}

impl Quality {
    /// What the word makes of step `n`: `now` is the step's alteration before the word,
    /// `None` when the chord lacks the step. Only `maj` brings a step the chord lacks.
    fn on(self, n: i64, now: Option<i64>) -> Option<i64> {
        match (self, n) {
            (Quality::Minor, 3) => now.map(|_| -1),
            (Quality::Diminished, 3 | 5 | 7) => now.map(|_| -1),
            // The augmented chord has a major third.
            (Quality::Augmented, 3) => now.map(|_| 0),
            (Quality::Augmented, 5) => now.map(|_| 1),
            (Quality::Major7, 7) => Some(1),
            (Quality::Suspended, 3) => None,
            _ => now,
        }
    }
}

impl Spec {
    /// Whether step `n` is among the added steps.
    fn adds(&self, n: i64) -> bool {
        self.additions
            .iter()
            .any(|a| matches!(*a, Addition::Step(m, _) if m == n))
    }

    /// The alteration of step `n` once every word of the modifier string has acted on it,
    /// `None` when the chord lacks the step.
    fn step(&self, n: i64) -> Option<i64> {
        // Thirds below the extent (at most 13) and the extent itself; a triad without one.
        let mut now = match self.extent {
            None => matches!(n, 1 | 3 | 5).then_some(0),
            Some((extent, alter)) => {
                let top = extent.min(13);
                if n == top {
                    Some(if extent > 13 { 0 } else { alter })
                } else {
                    (n % 2 == 1 && n < top).then_some(0)
                }
            }
        };
        if let Some(q) = self.lead {
            now = q.on(n, now);
        }
        // `c:5` is a power chord.
        if n == 3 && self.extent == Some((5, 0)) {
            now = None;
        }
        // A later word on the same step replaces an earlier one.
        for a in &self.additions {
            now = match *a {
                Addition::Step(m, alter) if m == n => Some(alter),
                Addition::Step(..) => now,
                Addition::Quality(q) => q.on(n, now),
            };
        }
        if self.removals.contains(&n) {
            now = None;
        }
        now
    }
}

/// The chord's members above C, ascending.
fn members(spec: &Spec) -> Vec<Member> {
    // `sus` with neither a second nor a fourth after it is `sus4`.
    let fourth = spec.lead == Some(Quality::Suspended) && !spec.adds(2) && !spec.adds(4);
    // A natural eleventh that is not written is left out over a major third.
    let written = spec.extent.is_some_and(|e| e.0 == 11) || spec.adds(11);
    let no_eleventh = !written && spec.step(11) == Some(0) && spec.step(3) == Some(0);
    (1..=MAX_STEP)
        .filter_map(|number| {
            let alter = match number {
                4 if fourth => Some(0),
                11 if no_eleventh => None,
                _ => spec.step(number),
            };
            alter.map(|alter| Member { number, alter })
        })
        .collect()
}

/// Diatonic position (octave * 7 + step) of a placed pitch.
fn diatonic(p: &Placed) -> i64 {
    p.octave * 7 + p.degree
}

/// Pitch order: by note name and octave, then by alteration.
fn height(p: &Placed) -> (i64, i64) {
    (diatonic(p), p.alter)
}

/// A chord tone over the root: degree from C, octave and alteration in semitones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placed {
    degree: i64,
    octave: i64,
    alter: i64,
}

fn step_index(step: Step) -> i64 {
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

const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

/// Alterations are kept in quarter tones, as `Alter` stores them.
fn placed(p: RawPitch) -> Placed {
    Placed {
        degree: step_index(p.step),
        octave: p.octave.unwrap_or(4),
        alter: i64::from(p.alter.halves()),
    }
}

fn raw(p: Placed) -> Option<RawPitch> {
    let halves = i8::try_from(p.alter).ok()?;
    Some(RawPitch {
        step: STEPS[p.degree as usize],
        alter: Alter::from_halves(halves)?,
        octave: Some(p.octave),
    })
}

/// `m` transposed by the interval from C to the root.
fn over(root: Placed, m: Member) -> Placed {
    let degrees = root.degree + m.degree();
    let degree = degrees % 7;
    let octave = root.octave + m.octave() + degrees / 7;
    let root_q = 2 * (root.octave * 12 + MAJOR[root.degree as usize]) + root.alter;
    let q = root_q + 2 * m.semitones();
    let natural = 2 * (octave * 12 + MAJOR[degree as usize]);
    Placed {
        degree,
        octave,
        alter: q - natural,
    }
}

/// `p` in the octave that puts it just below `above` (by note name).
fn below(p: Placed, above: Placed) -> Placed {
    Placed {
        octave: above.octave - i64::from(above.degree <= p.degree),
        ..p
    }
}

/// The chord with its tone `chord[k]` as the bass, placed just below the chord's lowest tone;
/// the chord keeps no other tone of its name. A tone above the bass's old place takes the
/// same octave drop when that puts it under the chord's lowest tone: `c:9/e` is
/// `<e g bf c' d''>`, `c:10/d` is `<d e c' e' g' bf'>`. A bass that was the lowest tone
/// moves alone.
fn inverted(chord: &[Placed], k: usize) -> Vec<Placed> {
    let tone = chord[k];
    let bass = below(tone, chord[0]);
    let down = tone.octave - bass.octave;
    let named = |x: &Placed| x.degree == tone.degree && x.alter == tone.alter;
    let mut out = vec![bass];
    for (i, x) in chord.iter().enumerate() {
        if named(x) {
            continue;
        }
        let moved = Placed {
            octave: x.octave - down,
            ..*x
        };
        if i > k && k > 0 && height(&moved) < height(&chord[0]) {
            out.push(moved);
        } else {
            out.push(*x);
        }
    }
    out
}

/// The chord's pitches, ascending, or `None` if one cannot be represented.
fn build(root: RawPitch, spec: &Spec) -> Option<Vec<RawPitch>> {
    let r = placed(root);
    // Ascending: the members are, and so are their pitches over the root.
    let mut chord: Vec<Placed> = members(spec).into_iter().map(|m| over(r, m)).collect();
    if let Some((slash, p)) = spec.slash {
        let p = placed(p);
        let tone = chord
            .iter()
            .position(|x| x.degree == p.degree && x.alter == p.alter)
            .filter(|_| slash == Slash::Inversion);
        match tone {
            Some(k) => chord = inverted(&chord, k),
            // An added bass goes below the written root.
            None => chord.push(below(p, r)),
        }
    }
    chord.sort_by_key(height);
    chord.into_iter().map(raw).collect()
}

impl Parser<'_> {
    /// Export mode: `\chordmode music` (`\relative` does not apply inside).
    pub(super) fn chord_mode_music(&mut self) -> R<Item> {
        let outer = (self.chord_mode, self.octaves);
        self.chord_mode = true;
        self.octaves = None;
        let music = self.item(Ctx::Free);
        (self.chord_mode, self.octaves) = outer;
        music
    }

    /// A chord-mode chord at the cursor: root, duration, modifiers and post-events. Its notes
    /// have no head-token offsets (no source token spells them); the chord has its root's.
    pub(super) fn chord_mode_chord(&mut self, ctx: Ctx) -> R<Item> {
        let pos = self.cur().map(|t| t.start);
        let mut root = self.pitch_tokens(ctx)?;
        root.octave = root.octave.map(|o| o + 1);
        let raw_dur = self.duration(ctx, true)?;
        let spec = self.chord_spec(ctx)?;
        let Some(pitches) = build(root, &spec) else {
            return Err(Self::fail(ctx, || "chord tone out of range".into()));
        };
        let dur = self.dur(raw_dur);
        let post = self.post(ctx, false, None)?;
        let mut notes = Vec::with_capacity(pitches.len());
        for p in &pitches {
            let pitch = self.pitch(*p);
            self.log.push(None);
            notes.push(ChordNote {
                pitch: Some(pitch),
                drum: None,
                accidental: None,
                pre: None,
                post: None,
            });
        }
        self.log.push(pos);
        self.set_last_chord(pitches.into_iter().map(super::ChordHead::Pitch).collect());
        Ok(Item::Chord(Chord {
            notes,
            dur,
            tremolo: None,
            post: (!post.is_empty()).then_some(post),
        }))
    }

    /// The modifier tokens after a chord-mode root and duration, as LilyPond reads them:
    /// whitespace does not end them (`c4:m7 9` adds a ninth) and `^` always starts the
    /// removals (`c1^\fermata` removes nothing). Numbers count only after a separator.
    fn chord_mod_tokens(&mut self, ctx: Ctx) -> R<Vec<ModTok>> {
        let bad = || "chord modifier".to_string();
        let mut out = Vec::new();
        while let Some(t) = self.cur() {
            let text = t.text.as_str();
            let tok = match t.kind {
                Kind::Colon => ModTok::Colon,
                Kind::Sign if text == "^" => ModTok::Caret,
                Kind::Sign if text == "/" || text == "/+" => {
                    let slash = if text == "/" {
                        Slash::Inversion
                    } else {
                        Slash::Bass
                    };
                    self.i += 1;
                    if !self.at(is_pitch_head) {
                        return Err(Self::fail(ctx, bad));
                    }
                    let p = self.pitch_tokens(ctx)?;
                    out.push(ModTok::Slash(slash, p));
                    continue;
                }
                _ if out.is_empty() => break,
                // `m`, `min`, `dim`, `aug`, `maj`, `sus`, glued or after a space.
                Kind::Word => match quality(text) {
                    Some(q) => ModTok::Quality(q),
                    None if t.space => break,
                    None => return Err(Self::fail(ctx, bad)),
                },
                Kind::Number | Kind::Duration if is_digits(text) => match step_number(text) {
                    Some(n) => ModTok::Step(n),
                    None => return Err(Self::fail(ctx, bad)),
                },
                Kind::Dot => ModTok::Dot,
                Kind::Sign if text == "+" => ModTok::Plus,
                Kind::Sign if text == "-" => ModTok::Minus,
                _ => break,
            };
            out.push(tok);
            self.i += 1;
        }
        Ok(out)
    }

    fn chord_spec(&mut self, ctx: Ctx) -> R<Spec> {
        let toks = self.chord_mod_tokens(ctx)?;
        spec_of(&toks).ok_or_else(|| Self::fail(ctx, || "chord modifier".to_string()))
    }
}

/// A chord-mode modifier token (LilyPond's own chord-entry tokens).
#[derive(Debug, Clone, Copy)]
enum ModTok {
    Colon,
    Caret,
    Slash(Slash, RawPitch),
    Quality(Quality),
    Step(i64),
    Plus,
    Minus,
    Dot,
}

/// `7`, `13`: a step number a modifier may name.
fn step_number(digits: &str) -> Option<i64> {
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    (1..=MAX_STEP).contains(&n).then_some(n)
}

/// The modifier tokens as a chord specification: `:` with an optional quality, the extent and
/// added steps or qualities, then `^` with removed steps, then a bass. `None` for any other
/// order or a stray token.
fn spec_of(toks: &[ModTok]) -> Option<Spec> {
    let mut spec = Spec::default();
    let mut k = 0;
    let at = |k: usize| toks.get(k).copied();
    // A step number and its alteration.
    let step = |k: &mut usize| -> Option<(i64, i64)> {
        let ModTok::Step(n) = at(*k)? else {
            return None;
        };
        *k += 1;
        let alter = match at(*k) {
            Some(ModTok::Plus) => 1,
            Some(ModTok::Minus) => -1,
            _ => return Some((n, 0)),
        };
        *k += 1;
        Some((n, alter))
    };
    let is_step = |k: usize| matches!(at(k), Some(ModTok::Step(_)));
    if matches!(at(k), Some(ModTok::Colon)) {
        k += 1;
        if let Some(ModTok::Quality(q)) = at(k) {
            k += 1;
            spec.lead = Some(q);
        }
        if spec.lead != Some(Quality::Suspended) {
            spec.extent = step(&mut k);
        }
        // Added steps and later qualities; a dot only separates two steps.
        let mut after_step = spec.extent.is_some();
        loop {
            match at(k) {
                Some(ModTok::Step(_)) => {
                    let (n, alter) = step(&mut k)?;
                    spec.additions.push(Addition::Step(n, alter));
                    after_step = true;
                }
                Some(ModTok::Quality(q)) => {
                    k += 1;
                    spec.additions.push(Addition::Quality(q));
                    after_step = false;
                }
                Some(ModTok::Dot) if after_step && is_step(k + 1) => k += 1,
                _ => break,
            }
        }
    }
    if matches!(at(k), Some(ModTok::Caret)) {
        k += 1;
        // `^` alone removes nothing.
        while is_step(k) {
            let (n, _) = step(&mut k)?;
            spec.removals.push(n);
            if matches!(at(k), Some(ModTok::Dot)) && is_step(k + 1) {
                k += 1;
            }
        }
    }
    if let Some(ModTok::Slash(slash, p)) = at(k) {
        k += 1;
        spec.slash = Some((slash, p));
    }
    (k == toks.len()).then_some(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(step: Step, halves: i8, octave: i64) -> RawPitch {
        RawPitch {
            step,
            alter: Alter::from_halves(halves).unwrap(),
            octave: Some(octave),
        }
    }

    /// LilyPond spelling of a chord, e.g. "c' ef' g' bf'".
    fn spell(pitches: &[RawPitch]) -> String {
        pitches
            .iter()
            .map(|x| {
                let name = ["c", "d", "e", "f", "g", "a", "b"][step_index(x.step) as usize];
                let acc = match x.alter.halves() {
                    -4 => "ff",
                    -2 => "f",
                    0 => "",
                    2 => "s",
                    4 => "ss",
                    _ => "?",
                };
                let o = x.octave.unwrap() - 3;
                let marks = if o >= 0 {
                    "'".repeat(o as usize)
                } else {
                    ",".repeat((-o) as usize)
                };
                format!("{name}{acc}{marks}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn spec(lead: Option<Quality>, extent: Option<(i64, i64)>, additions: &[Addition]) -> Spec {
        Spec {
            lead,
            extent,
            additions: additions.to_vec(),
            ..Spec::default()
        }
    }

    #[test]
    fn members_follow_lilypond() {
        use Addition::Step as Add;
        use Quality::{Augmented, Diminished, Major7, Minor, Suspended};
        let c4 = p(Step::C, 0, 4);
        // Expected spellings are LilyPond 2.26's \displayLilyMusic output.
        let cases: Vec<(Spec, &str)> = vec![
            (spec(None, None, &[]), "c' e' g'"),
            (spec(Some(Minor), Some((7, 0)), &[]), "c' ef' g' bf'"),
            (spec(Some(Diminished), None, &[]), "c' ef' gf'"),
            (spec(Some(Diminished), Some((7, 0)), &[]), "c' ef' gf' bff'"),
            (spec(Some(Augmented), Some((7, 0)), &[]), "c' e' gs' bf'"),
            (spec(Some(Major7), None, &[]), "c' e' g' b'"),
            (spec(Some(Major7), Some((9, 0)), &[]), "c' e' g' b' d''"),
            (spec(None, Some((13, 0)), &[]), "c' e' g' bf' d'' a''"),
            (
                spec(Some(Minor), Some((13, 0)), &[]),
                "c' ef' g' bf' d'' f'' a''",
            ),
            (spec(None, Some((12, 0)), &[]), "c' e' g' bf' d'' g''"),
            (spec(None, Some((11, 0)), &[]), "c' e' g' bf' d'' f''"),
            (spec(None, Some((20, 0)), &[]), "c' e' g' bf' d'' a''"),
            (
                spec(None, Some((13, 0)), &[Add(11, 0)]),
                "c' e' g' bf' d'' f'' a''",
            ),
            (spec(None, Some((5, 0)), &[]), "c' g'"),
            (spec(None, Some((5, 0)), &[Add(3, 0)]), "c' e' g'"),
            (spec(None, Some((5, -1)), &[]), "c' e' gf'"),
            (spec(None, Some((2, 0)), &[]), "c' d'"),
            (spec(None, Some((6, 0)), &[]), "c' e' g' a'"),
            (spec(None, Some((7, 1)), &[]), "c' e' g' b'"),
            (spec(None, Some((7, -1)), &[]), "c' e' g' bff'"),
            (spec(Some(Minor), Some((7, 1)), &[]), "c' ef' g' b'"),
            (spec(None, Some((7, 0)), &[Add(9, -1)]), "c' e' g' bf' df''"),
            (
                spec(None, Some((3, 0)), &[Add(5, 0), Add(15, 0)]),
                "c' e' g' c'''",
            ),
            (spec(Some(Suspended), None, &[]), "c' f' g'"),
            (spec(Some(Suspended), None, &[Add(2, 0)]), "c' d' g'"),
            (
                spec(None, Some((7, 0)), &[Addition::Quality(Suspended)]),
                "c' g' bf'",
            ),
            (
                spec(
                    None,
                    Some((7, 0)),
                    &[Addition::Quality(Suspended), Add(4, 0)],
                ),
                "c' f' g' bf'",
            ),
            (
                spec(Some(Major7), Some((7, 0)), &[Addition::Quality(Minor)]),
                "c' ef' g' b'",
            ),
            (spec(Some(Diminished), Some((5, 0)), &[]), "c' gf'"),
            // A quality alters the steps the chord has; only `maj` brings its seventh.
            (spec(Some(Minor), Some((2, 0)), &[]), "c' d'"),
            (spec(Some(Diminished), Some((4, 0)), &[]), "c' ef' f'"),
            (spec(Some(Augmented), Some((4, 0)), &[]), "c' e' f'"),
            (spec(Some(Augmented), Some((3, -1)), &[]), "c' e'"),
            (
                spec(Some(Minor), None, &[Addition::Quality(Augmented)]),
                "c' e' gs'",
            ),
            (
                spec(None, Some((5, 0)), &[Addition::Quality(Minor)]),
                "c' g'",
            ),
            (
                spec(None, Some((2, 0)), &[Addition::Quality(Major7)]),
                "c' d' b'",
            ),
            (
                spec(Some(Augmented), Some((5, 0)), &[Add(3, -1)]),
                "c' ef' gs'",
            ),
            // The seventh of a higher octave is minor too.
            (spec(Some(Suspended), None, &[Add(14, 0)]), "c' f' g' bf''"),
            (spec(None, Some((7, 0)), &[Add(14, 0)]), "c' e' g' bf' bf''"),
            (
                spec(None, Some((3, 0)), &[Add(5, 0), Add(14, 1)]),
                "c' e' g' b''",
            ),
            (
                spec(Some(Diminished), Some((7, 0)), &[Add(21, 0)]),
                "c' ef' gf' bff' bf'''",
            ),
        ];
        for (s, want) in cases {
            assert_eq!(spell(&build(c4, &s).unwrap()), want, "{s:?}");
        }
        let mut removed = spec(None, Some((9, 0)), &[]);
        removed.removals = vec![3, 5];
        assert_eq!(spell(&build(c4, &removed).unwrap()), "c' bf' d''");
    }

    #[test]
    fn roots_and_bass_notes_follow_lilypond() {
        let with = |root: RawPitch, extent: Option<(i64, i64)>, slash: Slash, bass: RawPitch| {
            let s = Spec {
                extent,
                slash: Some((slash, bass)),
                ..Spec::default()
            };
            spell(&build(root, &s).unwrap())
        };
        let c4 = p(Step::C, 0, 4);
        let e = p(Step::E, 0, 3);
        use Slash::*;
        assert_eq!(with(c4, None, Inversion, e), "e g c'");
        assert_eq!(with(c4, None, Inversion, p(Step::G, 0, 3)), "g c' e'");
        assert_eq!(with(c4, None, Inversion, p(Step::F, 0, 3)), "f c' e' g'");
        assert_eq!(with(c4, None, Bass, e), "e c' e' g'");
        assert_eq!(with(c4, None, Inversion, p(Step::E, -2, 3)), "ef c' e' g'");
        assert_eq!(with(c4, None, Inversion, p(Step::C, 0, 3)), "c e' g'");
        assert_eq!(with(c4, Some((9, 0)), Inversion, e), "e g bf c' d''");
        assert_eq!(
            with(c4, Some((9, 0)), Inversion, p(Step::D, 0, 3)),
            "d c' e' g' bf'"
        );
        assert_eq!(
            with(c4, Some((13, 0)), Inversion, p(Step::D, 0, 3)),
            "d a c' e' g' bf'"
        );
        let g4 = p(Step::G, 0, 4);
        assert_eq!(
            with(g4, Some((7, 0)), Inversion, p(Step::D, 0, 3)),
            "d' f' g' b'"
        );
        // A tone that moves down lands below the lowest tone left in place.
        assert_eq!(
            with(c4, Some((10, 0)), Inversion, p(Step::D, 0, 3)),
            "d e c' e' g' bf'"
        );
        let full = |extent, additions: &[Addition], removals: &[i64], slash, bass| {
            let s = Spec {
                extent,
                additions: additions.to_vec(),
                removals: removals.to_vec(),
                slash: Some((slash, bass)),
                ..Spec::default()
            };
            spell(&build(c4, &s).unwrap())
        };
        use Addition::Step as Add;
        let third = Some((3, 0));
        // Every tone of the bass's name leaves the chord; `/+` keeps them all.
        let c3 = p(Step::C, 0, 3);
        assert_eq!(with(c4, Some((10, 0)), Inversion, e), "e g bf c' d''");
        assert_eq!(
            with(c4, Some((12, 0)), Inversion, p(Step::G, 0, 3)),
            "g bf c' e' d''"
        );
        assert_eq!(
            full(third, &[Add(5, 0), Add(15, 0)], &[], Inversion, c3),
            "c e' g'"
        );
        assert_eq!(
            full(third, &[Add(5, 0), Add(8, 0), Add(15, 0)], &[], Bass, c3),
            "c c' e' g' c'' c'''"
        );
        assert_eq!(
            full(
                third,
                &[Add(5, 0), Add(10, 0), Add(17, 0)],
                &[],
                Inversion,
                e
            ),
            "e g c'"
        );
        // Only a tone of the bass's own alteration is one of its name.
        assert_eq!(
            full(third, &[Add(5, 0), Add(10, -1)], &[], Inversion, e),
            "e g c' ef''"
        );
        // Tones on the lowest tone's step compare by alteration.
        assert_eq!(
            full(third, &[Add(5, 0), Add(8, -1)], &[], Inversion, e),
            "e g cf' c'"
        );
        assert_eq!(
            full(third, &[Add(5, 0), Add(8, 1)], &[], Inversion, e),
            "e g c' cs''"
        );
        // Without its root the chord's lowest tone places an inversion; an added bass
        // still goes below the written root.
        let seventh = Some((7, 0));
        assert_eq!(full(seventh, &[], &[1], Inversion, e), "e g' bf'");
        assert_eq!(
            full(seventh, &[], &[1], Inversion, p(Step::G, 0, 3)),
            "g bf e'"
        );
        assert_eq!(
            full(seventh, &[], &[1], Inversion, p(Step::D, 0, 3)),
            "d e' g' bf'"
        );
        assert_eq!(full(Some((8, 0)), &[], &[1], Inversion, c3), "c' e' g' bf'");
        assert_eq!(full(Some((8, 0)), &[], &[1], Bass, c3), "c e' g' bf' c''");
        assert_eq!(
            full(Some((9, 0)), &[], &[1], Inversion, p(Step::G, 0, 3)),
            "g bf d' e'"
        );
        assert_eq!(
            full(Some((13, 0)), &[], &[1, 3], Inversion, p(Step::A, 0, 3)),
            "a g' bf' d'' f''"
        );
        assert_eq!(
            full(Some((13, 0)), &[], &[1, 3], Inversion, p(Step::B, -2, 3)),
            "bf d' f' g' a''"
        );
        assert_eq!(with(g4, None, Inversion, p(Step::B, 0, 3)), "b d' g'");
        // Spelling over altered roots.
        assert_eq!(
            spell(&build(p(Step::B, 2, 4), &spec(None, Some((7, 0)), &[])).unwrap()),
            "bs' dss'' fss'' as''"
        );
        assert_eq!(
            spell(&build(p(Step::D, -2, 4), &spec(None, Some((7, 0)), &[])).unwrap()),
            "df' f' af' cf''"
        );
    }

    #[test]
    fn step_numbers() {
        assert_eq!(step_number("7"), Some(7));
        assert_eq!(step_number("13"), Some(13));
        assert_eq!(step_number("0"), None);
        assert_eq!(step_number("30"), None);
        assert_eq!(step_number("99999999999999999999"), None);
    }

    /// Modifier token sequences as LilyPond 2.26 reads them (`\displayLilyMusic`).
    #[test]
    fn modifier_tokens_follow_lilypond() {
        use ModTok::*;
        let c4 = p(crate::model::Step::C, 0, 4);
        let chord = |toks: &[ModTok]| spec_of(toks).map(|s| spell(&build(c4, &s).unwrap()));
        let m = Quality(super::Quality::Minor);
        // `c:m7 4 8` adds the fourth and the octave.
        assert_eq!(
            chord(&[Colon, m, Step(7), Step(4), Step(8)]).as_deref(),
            Some("c' ef' f' g' bf' c''")
        );
        // `c:m7 4. 8`
        assert_eq!(
            chord(&[Colon, m, Step(7), Step(4), Dot, Step(8)]).as_deref(),
            Some("c' ef' f' g' bf' c''")
        );
        // `c:m7 3`: the added major third replaces the minor one.
        assert_eq!(
            chord(&[Colon, m, Step(7), Step(3)]).as_deref(),
            Some("c' e' g' bf'")
        );
        // `c:7 9- 11+`
        assert_eq!(
            chord(&[Colon, Step(7), Step(9), Minus, Step(11), Plus]).as_deref(),
            Some("c' e' g' bf' df'' fs''")
        );
        // `c:9 ^7`, `c:7 ^5 .3`, `c^7` and `c:7 ^`
        assert_eq!(
            chord(&[Colon, Step(9), Caret, Step(7)]).as_deref(),
            Some("c' e' g' d''")
        );
        assert_eq!(
            chord(&[Colon, Step(7), Caret, Step(5), Dot, Step(3)]).as_deref(),
            Some("c' bf'")
        );
        assert_eq!(chord(&[Caret, Step(7)]).as_deref(), Some("c' e' g'"));
        assert_eq!(
            chord(&[Colon, Step(7), Caret]).as_deref(),
            Some("c' e' g' bf'")
        );
        // `c:7 9.11 /g`
        let g3 = p(crate::model::Step::G, 0, 3);
        assert_eq!(
            chord(&[
                Colon,
                Step(7),
                Step(9),
                Dot,
                Step(11),
                Slash(super::Slash::Inversion, g3)
            ])
            .as_deref(),
            Some("g bf c' e' d'' f''")
        );
        // LilyPond refuses these: `c:m7:9`, `c/g:9`, `c:7 4..8`.
        assert_eq!(chord(&[Colon, m, Step(7), Colon, Step(9)]), None);
        assert_eq!(
            chord(&[Slash(super::Slash::Inversion, g3), Colon, Step(9)]),
            None
        );
        assert_eq!(chord(&[Colon, Step(7), Step(4), Dot, Dot, Step(8)]), None);
    }
}
