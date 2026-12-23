//! Chord symbols: the chords `\chordmode` enters and their MusicXML `<harmony>`: root, kind
//! with its usual text, degrees relative to the kind, and the bass after the slash.
//!
//! A chord-mode chord means what the LilyPond input language defines (Notation Reference,
//! "Chord mode"): a major triad by default, thirds up to the first step number with a minor
//! seventh, quality words, added, altered and removed steps, inversions and added bass
//! notes. It is held as its degrees, each with its alteration from the dominant chord (major
//! and perfect intervals, minor seventh), the form the MusicXML kinds use too.

use std::collections::BTreeMap;

use crate::error::{ExportError, R};
use crate::timeline::{Interval, SPitch};
use crate::xml::El;

/// Largest chord step number accepted (`c:13` is the usual top).
const MAX_STEP: u32 = 30;

/// Semitones above the root of each diatonic step of the major scale.
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// A chord tone above the root: diatonic steps (0 = root, 2 = third, 8 = ninth) and quarter
/// tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub steps: i32,
    pub q: i32,
}

/// Chord-mode modifier words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Minor,
    Aug,
    Dim,
    Maj,
    Sus,
}

impl Word {
    pub fn parse(text: &str) -> Option<Word> {
        Some(match text {
            "m" | "min" => Word::Minor,
            "aug" => Word::Aug,
            "dim" => Word::Dim,
            "maj" => Word::Maj,
            "sus" => Word::Sus,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModItem {
    Word(Word),
    /// A step number with its alteration in semitones (`9-` is -1).
    Step(u32, i32),
}

/// What follows a chord-mode root: `:` and its items, `^` removals, `/` inversion and `/+`
/// bass (pitch classes as step 0..6 and quarter-tone alteration).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChordWords {
    pub colon: bool,
    pub items: Vec<ModItem>,
    pub removals: Vec<u32>,
    pub inversion: Option<(u8, i8)>,
    pub bass: Option<(u8, i8)>,
}

/// A chord of chord mode: the root, the chord tones above it (root included) and the note
/// after the slash, with the pitches it sounds, lowest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSpec {
    pub root: SPitch,
    pub tones: Vec<Tone>,
    pub bass: Option<SPitch>,
    pub pitches: Vec<SPitch>,
}

/// The tone of degree `number` (1 = root), `alter` semitones from its place in the dominant
/// chord: major and perfect intervals, and the minor seventh for 7.
fn degree_tone(number: u32, alter: i32) -> Tone {
    let s = number as i32 - 1;
    let seventh = if number == 7 { -1 } else { 0 };
    let semis = 12 * (s / 7) + MAJOR[(s % 7) as usize] + seventh + alter;
    Tone {
        steps: s,
        q: semis * 2,
    }
}

/// What a quality word does to one degree of a chord.
#[derive(Clone, Copy)]
enum Change {
    /// The degree takes this alteration where the chord has it.
    Alter(i32),
    /// The degree joins the chord with this alteration.
    Add(i32),
    /// The degree leaves the chord.
    Omit,
}

impl Word {
    /// The degrees a quality word changes, alterations counted from the dominant chord: `m`
    /// has the minor third, `aug` the augmented fifth over a major third, `dim` the lowered
    /// third, fifth and seventh, `maj` brings the major seventh and `sus` drops the third.
    fn changes(self) -> &'static [(u32, Change)] {
        match self {
            Word::Minor => &[(3, Change::Alter(-1))],
            Word::Aug => &[(3, Change::Alter(0)), (5, Change::Alter(1))],
            Word::Dim => &[
                (3, Change::Alter(-1)),
                (5, Change::Alter(-1)),
                (7, Change::Alter(-1)),
            ],
            Word::Maj => &[(7, Change::Add(1))],
            Word::Sus => &[(3, Change::Omit)],
        }
    }
}

/// The degrees of a chord by number, each once, with its alteration in semitones from the
/// dominant chord.
struct Degrees(BTreeMap<u32, i32>);

impl Degrees {
    /// The chord that reaches the degree `extent`: the unaltered thirds below it, then the
    /// extent itself (`6` is 1 3 5 6). An extent over 13 is the thirteenth chord.
    fn up_to(extent: u32, alter: i32) -> Degrees {
        let mut degrees: BTreeMap<u32, i32> = (1..=13)
            .step_by(2)
            .filter(|&third| third < extent)
            .map(|third| (third, 0))
            .collect();
        if extent <= 13 {
            degrees.insert(extent, alter);
        }
        Degrees(degrees)
    }

    fn put(&mut self, number: u32, alter: i32) {
        self.0.insert(number, alter);
    }

    fn omit(&mut self, number: u32) {
        self.0.remove(&number);
    }

    fn has(&self, number: u32, alter: i32) -> bool {
        self.0.get(&number) == Some(&alter)
    }

    fn apply(&mut self, word: Word) {
        for &(number, change) in word.changes() {
            match change {
                Change::Alter(alter) => {
                    if let Some(present) = self.0.get_mut(&number) {
                        *present = alter;
                    }
                }
                Change::Add(alter) => self.put(number, alter),
                Change::Omit => self.omit(number),
            }
        }
    }

    fn tones(&self) -> Vec<Tone> {
        self.0
            .iter()
            .map(|(&number, &alter)| degree_tone(number, alter))
            .collect()
    }
}

/// What is written after a chord-mode root, sorted by its role.
struct Formula<'w> {
    /// The quality word directly after the colon.
    quality: Option<Word>,
    /// The first step number: how far the thirds reach. After `sus` there is none, its
    /// numbers are all added steps.
    extent: Option<(u32, i32)>,
    /// Added steps and further words, in written order.
    added: &'w [ModItem],
    removed: &'w [u32],
}

impl<'w> Formula<'w> {
    fn read(w: &'w ChordWords) -> R<Formula<'w>> {
        let steps = w.items.iter().filter_map(|item| match item {
            ModItem::Step(number, _) => Some(number),
            ModItem::Word(_) => None,
        });
        if steps
            .chain(&w.removals)
            .any(|number| !(1..=MAX_STEP).contains(number))
        {
            return Err(ExportError::unsupported("unsupported chord step"));
        }
        let mut formula = Formula {
            quality: None,
            extent: None,
            added: &w.items,
            removed: &w.removals,
        };
        if w.colon {
            if let [ModItem::Word(word), rest @ ..] = formula.added {
                formula.quality = Some(*word);
                formula.added = rest;
            }
            if formula.quality != Some(Word::Sus) {
                if let [ModItem::Step(number, alter), rest @ ..] = formula.added {
                    formula.extent = Some((*number, *alter));
                    formula.added = rest;
                }
            }
        }
        Ok(formula)
    }

    /// Whether `number` is among the added steps, altered or not.
    fn adds(&self, number: u32) -> bool {
        self.added
            .iter()
            .any(|item| matches!(item, ModItem::Step(n, _) if *n == number))
    }
}

/// The tones of a chord-mode chord, root included, lowest first.
pub fn chord_tones(w: &ChordWords) -> R<Vec<Tone>> {
    let formula = Formula::read(w)?;
    let (extent, alter) = formula.extent.unwrap_or((5, 0));
    let mut chord = Degrees::up_to(extent, alter);
    if let Some(word) = formula.quality {
        chord.apply(word);
    }
    for item in formula.added {
        match *item {
            ModItem::Step(number, alter) => chord.put(number, alter),
            ModItem::Word(word) => chord.apply(word),
        }
    }
    for &number in formula.removed {
        chord.omit(number);
    }
    // `sus` without a second or fourth of its own is the suspended fourth.
    if formula.quality == Some(Word::Sus) && !formula.adds(2) && !formula.adds(4) {
        chord.put(4, 0);
    }
    // The perfect eleventh of a longer chord gives way to a major third; only a chord that
    // names the eleventh keeps both.
    let names_11 = formula.extent.is_some_and(|(number, _)| number == 11) || formula.adds(11);
    if !names_11 && chord.has(11, 0) && chord.has(3, 0) {
        chord.omit(11);
    }
    // `:5` is the power chord of root and fifth; an added third restores the triad.
    if formula.extent == Some((5, 0)) && !formula.adds(3) {
        chord.omit(3);
    }
    Ok(chord.tones())
}

fn out_of_range() -> ExportError {
    ExportError::unsupported("chord pitch out of range")
}

/// The pitch of `class` next under `root`: a class at or above the root's note name lies
/// in the octave below.
fn beneath(root: SPitch, class: (u8, i8)) -> SPitch {
    SPitch {
        step: class.0,
        alter: class.1,
        octave: root.octave - i8::from(root.step <= class.0),
    }
}

/// Takes the chord tone at `k` out of `pitches` (lowest first) on its way down to `low`.
/// The tones from its height upwards go down the same octaves, lowest first, as long as
/// each comes to lie under the lowest tone of the chord. A tone that was the lowest itself
/// goes alone.
fn sink(pitches: &mut Vec<SPitch>, k: usize, low: SPitch) -> R<()> {
    let tone = pitches.remove(k);
    let octaves = i32::from(low.octave) - i32::from(tone.octave);
    let down = Interval {
        steps: octaves * 7,
        halves: octaves * 24,
    };
    let lowest = pitches.first().map(|p| p.height());
    let Some(floor) = lowest.filter(|&height| height < tone.height()) else {
        return Ok(());
    };
    for p in pitches.iter_mut().filter(|p| p.height() >= tone.height()) {
        let moved = p.transposed(down).ok_or_else(out_of_range)?;
        if moved.height() >= floor {
            break;
        }
        *p = moved;
    }
    Ok(())
}

impl ChordSpec {
    /// The chord `root` (in chord-mode octave) and the modifiers enter.
    pub fn build(root: SPitch, w: &ChordWords) -> R<ChordSpec> {
        let tones = chord_tones(w)?;
        let mut pitches = tones
            .iter()
            .map(|t| {
                root.transposed(Interval {
                    steps: t.steps,
                    halves: t.q,
                })
            })
            .collect::<Option<Vec<SPitch>>>()
            .ok_or_else(out_of_range)?;
        let by_height = |p: &SPitch| (p.height(), p.diatonic());
        pitches.sort_by_key(by_height);
        // The pitch after `/` goes to the bottom if the chord has it. Any other pitch is a
        // bass note under the chord, in place of one written with `/+`.
        let mut under_chord = w.bass;
        let mut shown = None;
        if let Some(class) = w.inversion {
            match pitches.iter().position(|p| (p.step, p.alter) == class) {
                Some(k) => {
                    let low = beneath(root, class);
                    sink(&mut pitches, k, low)?;
                    pitches.push(low);
                    shown = Some(low);
                }
                None => under_chord = Some(class),
            }
        }
        if let Some(class) = under_chord {
            let low = beneath(root, class);
            pitches.push(low);
            shown = shown.or(Some(low));
        }
        pitches.sort_by_key(by_height);
        Ok(ChordSpec {
            root,
            tones,
            bass: shown,
            pitches,
        })
    }

    /// A chord of written notes as LilyPond names it: the lowest note is the root.
    pub fn from_pitches(pitches: &[SPitch]) -> Option<ChordSpec> {
        let mut sorted: Vec<SPitch> = pitches.to_vec();
        sorted.sort_by_key(|p| (p.height(), p.diatonic()));
        let root = *sorted.first()?;
        let mut tones: Vec<Tone> = Vec::new();
        for p in &sorted {
            let iv = Interval::between(root, *p);
            let t = folded(Tone {
                steps: iv.steps,
                q: iv.halves,
            });
            if !tones.contains(&t) {
                tones.push(t);
            }
        }
        tones.sort_by_key(|t| (t.steps, t.q));
        Some(ChordSpec {
            root,
            tones,
            bass: None,
            pitches: sorted,
        })
    }
}

/// A tone as a chord degree: ninths, elevenths and thirteenths stay compound, other tones
/// above the octave fold down (an octave of the root becomes the root).
fn folded(t: Tone) -> Tone {
    if t.steps < 7 {
        return t;
    }
    let octaves = t.steps / 7;
    let s = t.steps % 7;
    let keep = if matches!(s, 1 | 3 | 5) { 1 } else { 0 };
    Tone {
        steps: s + 7 * keep,
        q: t.q - 24 * (octaves - keep),
    }
}

/// One `<degree>`: value, alteration in quarter tones, type, and whether it prints (the kind
/// text may already say it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Degree {
    pub value: u32,
    pub alter_q: i32,
    pub ty: &'static str,
    pub print: bool,
}

/// A MusicXML chord symbol. `root` is `None` for no chord (N.C.).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harmony {
    pub root: Option<(u8, i8)>,
    pub kind: &'static str,
    pub text: String,
    pub degrees: Vec<Degree>,
    pub bass: Option<(u8, i8)>,
}

/// Each kind with the degrees it implies (alterations in quarter tones relative to the
/// dominant chord: major and perfect intervals, minor seventh) and its usual text.
fn kind_degrees(kind: &str) -> &'static [(u32, i32)] {
    match kind {
        "major" => &[(3, 0), (5, 0)],
        "minor" => &[(3, -2), (5, 0)],
        "augmented" => &[(3, 0), (5, 2)],
        "diminished" => &[(3, -2), (5, -2)],
        "dominant" => &[(3, 0), (5, 0), (7, 0)],
        "major-seventh" => &[(3, 0), (5, 0), (7, 2)],
        "minor-seventh" => &[(3, -2), (5, 0), (7, 0)],
        "diminished-seventh" => &[(3, -2), (5, -2), (7, -2)],
        "augmented-seventh" => &[(3, 0), (5, 2), (7, 0)],
        "half-diminished" => &[(3, -2), (5, -2), (7, 0)],
        "major-minor" => &[(3, -2), (5, 0), (7, 2)],
        "major-sixth" => &[(3, 0), (5, 0), (6, 0)],
        "minor-sixth" => &[(3, -2), (5, 0), (6, 0)],
        "dominant-ninth" => &[(3, 0), (5, 0), (7, 0), (9, 0)],
        "major-ninth" => &[(3, 0), (5, 0), (7, 2), (9, 0)],
        "minor-ninth" => &[(3, -2), (5, 0), (7, 0), (9, 0)],
        "dominant-11th" => &[(3, 0), (5, 0), (7, 0), (9, 0), (11, 0)],
        "major-11th" => &[(3, 0), (5, 0), (7, 2), (9, 0), (11, 0)],
        "minor-11th" => &[(3, -2), (5, 0), (7, 0), (9, 0), (11, 0)],
        "dominant-13th" => &[(3, 0), (5, 0), (7, 0), (9, 0), (11, 0), (13, 0)],
        "major-13th" => &[(3, 0), (5, 0), (7, 2), (9, 0), (11, 0), (13, 0)],
        "minor-13th" => &[(3, -2), (5, 0), (7, 0), (9, 0), (11, 0), (13, 0)],
        "suspended-second" => &[(2, 0), (5, 0)],
        "suspended-fourth" => &[(4, 0), (5, 0)],
        "power" => &[(5, 0)],
        _ => &[],
    }
}

fn kind_text(kind: &str) -> &'static str {
    match kind {
        "minor" => "m",
        "augmented" => "+",
        "diminished" => "dim",
        "dominant" => "7",
        "major-seventh" => "maj7",
        "minor-seventh" => "m7",
        "diminished-seventh" => "dim7",
        "augmented-seventh" => "+7",
        "half-diminished" => "m7b5",
        "major-minor" => "m(maj7)",
        "major-sixth" => "6",
        "minor-sixth" => "m6",
        "dominant-ninth" => "9",
        "major-ninth" => "maj9",
        "minor-ninth" => "m9",
        "dominant-11th" => "11",
        "major-11th" => "maj11",
        "minor-11th" => "m11",
        "dominant-13th" => "13",
        "major-13th" => "maj13",
        "minor-13th" => "m13",
        "suspended-second" => "sus2",
        "suspended-fourth" => "sus4",
        "power" => "5",
        "none" => "N.C.",
        _ => "",
    }
}

/// The kind of a chord given its degrees (number -> alteration in quarter tones relative to
/// the dominant chord).
fn classify(d: &BTreeMap<u32, i32>) -> &'static str {
    let third = d.get(&3).copied();
    let fifth = d.get(&5).copied();
    let seventh = d.get(&7).copied();
    if third.is_none() {
        if d.get(&4) == Some(&0) {
            return "suspended-fourth";
        }
        if d.get(&2) == Some(&0) {
            return "suspended-second";
        }
        if fifth == Some(0) && d.len() == 1 {
            return "power";
        }
    }
    let base = if third == Some(-2) {
        match (fifth, seventh) {
            (Some(-2), Some(-2)) => "diminished-seventh",
            (Some(-2), Some(0)) => "half-diminished",
            (Some(-2), _) => "diminished",
            (_, Some(2)) => "major-minor",
            (_, Some(_)) => "minor-seventh",
            (_, None) if d.get(&6) == Some(&0) => "minor-sixth",
            _ => "minor",
        }
    } else {
        // A major third, or none (then subtracted from a major chord).
        match (fifth, seventh) {
            (Some(2), Some(0)) => "augmented-seventh",
            (_, Some(2)) => "major-seventh",
            (_, Some(_)) => "dominant",
            (Some(2), None) => "augmented",
            (_, None) if d.get(&6) == Some(&0) => "major-sixth",
            _ => "major",
        }
    };
    // Natural ninths, elevenths and thirteenths extend a seventh chord.
    let family = match base {
        "dominant" => ["dominant-ninth", "dominant-11th", "dominant-13th"],
        "major-seventh" => ["major-ninth", "major-11th", "major-13th"],
        "minor-seventh" => ["minor-ninth", "minor-11th", "minor-13th"],
        _ => return base,
    };
    if d.get(&9) != Some(&0) {
        return base;
    }
    if d.get(&13) == Some(&0) {
        return family[2];
    }
    if d.get(&11) == Some(&0) {
        return family[1];
    }
    family[0]
}

/// Degree number of a tone (2 and 9, 4 and 11, 6 and 13 stay apart).
fn degree_of(t: Tone) -> u32 {
    (t.steps + 1).max(1) as u32
}

impl Harmony {
    pub fn no_chord() -> Harmony {
        Harmony {
            root: None,
            kind: "none",
            text: kind_text("none").to_string(),
            degrees: Vec::new(),
            bass: None,
        }
    }

    pub fn of(spec: &ChordSpec) -> Harmony {
        let mut d: BTreeMap<u32, i32> = BTreeMap::new();
        for t in spec
            .tones
            .iter()
            .map(|t| folded(*t))
            .filter(|t| t.steps > 0)
        {
            let n = degree_of(t);
            d.entry(n).or_insert(t.q - degree_tone(n, 0).q);
        }
        let kind = classify(&d);
        let implied = kind_degrees(kind);
        let mut degrees: Vec<Degree> = Vec::new();
        for (&n, &a) in &d {
            match implied.iter().find(|(m, _)| *m == n) {
                Some((_, ia)) if *ia == a => {}
                Some((_, ia)) => degrees.push(Degree {
                    value: n,
                    alter_q: a - ia,
                    ty: "alter",
                    print: true,
                }),
                None => degrees.push(Degree {
                    value: n,
                    alter_q: a,
                    ty: "add",
                    print: true,
                }),
            }
        }
        for (n, _) in implied {
            if !d.contains_key(n) {
                degrees.push(Degree {
                    value: *n,
                    alter_q: 0,
                    ty: "subtract",
                    print: true,
                });
            }
        }
        degrees.sort_by_key(|g| g.value);
        let mut text = kind_text(kind).to_string();
        // Spellings that already name a degree: 7sus4 and 9sus4, and 13 (no 11 in
        // LilyPond's 13 chord).
        let sus = matches!(kind, "suspended-fourth" | "suspended-second");
        let plain_add = |g: &Degree, n: u32| g.value == n && g.alter_q == 0 && g.ty == "add";
        let has_add = |n: u32| degrees.iter().any(|g| plain_add(g, n));
        let sus_lead = match (sus && has_add(7), has_add(9)) {
            (true, true) => Some((9, "9")),
            (true, false) => Some((7, "7")),
            _ => None,
        };
        if let Some((_, lead)) = sus_lead {
            text = format!("{lead}{text}");
        }
        for g in &mut degrees {
            if let Some((top, _)) = sus_lead {
                if g.ty == "add" && g.alter_q == 0 && (g.value == 7 || g.value == top) {
                    g.print = false;
                }
            }
            if kind.ends_with("13th") && g.value == 11 && g.ty == "subtract" {
                g.print = false;
            }
        }
        Harmony {
            root: Some((spec.root.step, spec.root.alter)),
            kind,
            text,
            degrees,
            bass: spec.bass.map(|b| (b.step, b.alter)),
        }
    }

    /// The symbol moved by an interval (root and bass); `None` when a spelling leaves the
    /// double accidentals.
    pub fn transposed(&self, iv: Interval) -> Option<Harmony> {
        let mv = |(step, alter): (u8, i8)| {
            SPitch {
                step,
                alter,
                octave: 4,
            }
            .transposed(iv)
            .map(|p| (p.step, p.alter))
        };
        let mut out = self.clone();
        if let Some(r) = self.root {
            out.root = Some(mv(r)?);
        }
        if let Some(b) = self.bass {
            out.bass = Some(mv(b)?);
        }
        Some(out)
    }

    /// The `<harmony>` element; `offset` (divisions, already written) places it after the
    /// note it precedes.
    pub fn element(&self, print: bool, offset: Option<String>, staff: Option<u32>) -> El {
        const STEPS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];
        let mut el = El::new("harmony");
        if !print {
            el.set_attr("print-object", "no");
        }
        let mut root = El::new("root");
        match self.root {
            Some((step, alter)) => {
                root.push(El::text("root-step", STEPS[usize::from(step % 7)]));
                if alter != 0 {
                    root.push(El::text("root-alter", semitones(i32::from(alter))));
                }
            }
            // No chord: a root is required but must not print.
            None => root.push(El::text("root-step", "C").attr("text", "")),
        }
        el.push(root);
        el.push(El::text("kind", self.kind).attr("text", self.text.clone()));
        if let Some((step, alter)) = self.bass {
            let mut b = El::new("bass");
            b.push(El::text("bass-step", STEPS[usize::from(step % 7)]));
            if alter != 0 {
                b.push(El::text("bass-alter", semitones(i32::from(alter))));
            }
            el.push(b);
        }
        for g in &self.degrees {
            let mut d = El::new("degree");
            if !g.print {
                d.set_attr("print-object", "no");
            }
            d.push(El::text("degree-value", g.value.to_string()));
            d.push(El::text("degree-alter", semitones(g.alter_q)));
            d.push(El::text("degree-type", g.ty));
            el.push(d);
        }
        if let Some(o) = offset {
            el.push(El::text("offset", o));
        }
        if let Some(s) = staff {
            el.push(El::text("staff", s.to_string()));
        }
        el
    }
}

/// Quarter tones as MusicXML semitones (`-1`, `0.5`).
fn semitones(q: i32) -> String {
    if q % 2 == 0 {
        (q / 2).to_string()
    } else {
        format!("{}", f64::from(q) / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(colon: bool, items: Vec<ModItem>) -> ChordWords {
        ChordWords {
            colon,
            items,
            ..ChordWords::default()
        }
    }

    fn c4() -> SPitch {
        SPitch {
            step: 0,
            alter: 0,
            octave: 4,
        }
    }

    fn name(w: &ChordWords) -> Harmony {
        Harmony::of(&ChordSpec::build(c4(), w).unwrap())
    }

    fn degrees(h: &Harmony) -> Vec<(u32, i32, &'static str)> {
        h.degrees
            .iter()
            .map(|d| (d.value, d.alter_q / 2, d.ty))
            .collect()
    }

    use ModItem::{Step as S, Word as W};

    #[test]
    fn kinds_of_common_chords() {
        let cases: Vec<(Vec<ModItem>, &str)> = vec![
            (vec![], "major"),
            (vec![W(Word::Minor)], "minor"),
            (vec![W(Word::Dim)], "diminished"),
            (vec![W(Word::Aug)], "augmented"),
            (vec![S(7, 0)], "dominant"),
            (vec![W(Word::Maj), S(7, 0)], "major-seventh"),
            (vec![W(Word::Maj)], "major-seventh"),
            (vec![W(Word::Minor), S(7, 0)], "minor-seventh"),
            (vec![W(Word::Dim), S(7, 0)], "diminished-seventh"),
            (vec![W(Word::Aug), S(7, 0)], "augmented-seventh"),
            (vec![W(Word::Minor), S(7, 0), S(5, -1)], "half-diminished"),
            (vec![W(Word::Minor), S(7, 1)], "major-minor"),
            (vec![S(6, 0)], "major-sixth"),
            (vec![W(Word::Minor), S(6, 0)], "minor-sixth"),
            (vec![S(9, 0)], "dominant-ninth"),
            (vec![W(Word::Maj), S(9, 0)], "major-ninth"),
            (vec![W(Word::Minor), S(9, 0)], "minor-ninth"),
            (vec![S(11, 0)], "dominant-11th"),
            (vec![W(Word::Minor), S(11, 0)], "minor-11th"),
            (vec![S(13, 0)], "dominant-13th"),
            (vec![W(Word::Sus), S(2, 0)], "suspended-second"),
            (vec![W(Word::Sus), S(4, 0)], "suspended-fourth"),
            (vec![W(Word::Sus)], "suspended-fourth"),
            (vec![S(5, 0)], "power"),
            (vec![S(1, 0), S(5, 0)], "power"),
            (vec![S(1, 0), S(5, 0), S(8, 0)], "power"),
        ];
        for (items, kind) in cases {
            let h = name(&words(true, items.clone()));
            assert_eq!(h.kind, kind, "{items:?}");
        }
    }

    #[test]
    fn degrees_add_alter_and_subtract() {
        // G7b9, G7#5 (augmented seventh), G7b5, G7#11, G7(no3), C13 without the 11.
        let h = name(&words(true, vec![S(7, 0), S(9, -1)]));
        assert_eq!((h.kind, degrees(&h)), ("dominant", vec![(9, -1, "add")]));
        let h = name(&words(true, vec![S(7, 0), S(5, 1)]));
        assert_eq!((h.kind, degrees(&h)), ("augmented-seventh", vec![]));
        let h = name(&words(true, vec![S(7, 0), S(5, -1)]));
        assert_eq!((h.kind, degrees(&h)), ("dominant", vec![(5, -1, "alter")]));
        let h = name(&words(true, vec![S(7, 0), S(11, 1)]));
        assert_eq!((h.kind, degrees(&h)), ("dominant", vec![(11, 1, "add")]));
        let mut w = words(true, vec![S(7, 0)]);
        w.removals = vec![3];
        let h = name(&w);
        assert_eq!(
            (h.kind, degrees(&h)),
            ("dominant", vec![(3, 0, "subtract")])
        );
        let h = name(&words(true, vec![S(13, 0)]));
        assert_eq!(degrees(&h), vec![(11, 0, "subtract")]);
        assert_eq!((h.text.as_str(), h.degrees[0].print), ("13", false));
        let h = name(&words(true, vec![S(13, 0), S(11, 1)]));
        assert_eq!(
            (h.kind, degrees(&h)),
            ("dominant-13th", vec![(11, 1, "alter")])
        );
        // 6/9, add9, 7sus4.
        let h = name(&words(true, vec![S(6, 0), S(9, 0)]));
        assert_eq!((h.kind, degrees(&h)), ("major-sixth", vec![(9, 0, "add")]));
        let h = name(&words(true, vec![S(3, 0), S(5, 0), S(9, 0)]));
        assert_eq!((h.kind, degrees(&h)), ("major", vec![(9, 0, "add")]));
        let h = name(&words(true, vec![S(7, 0), W(Word::Sus), S(4, 0)]));
        assert_eq!(
            (h.kind, degrees(&h), h.text.as_str()),
            ("suspended-fourth", vec![(7, 0, "add")], "7sus4")
        );
        let h = name(&words(true, vec![S(9, 0), W(Word::Sus), S(4, 0)]));
        assert_eq!(
            (h.kind, degrees(&h), h.text.as_str()),
            (
                "suspended-fourth",
                vec![(7, 0, "add"), (9, 0, "add")],
                "9sus4"
            )
        );
        assert!(h.degrees.iter().all(|g| !g.print));
    }

    #[test]
    fn chord_mode_pitches_and_slashes() {
        let pitch = |s: &SPitch| (s.step, s.alter, s.octave);
        // c:m7 = C4 Eb4 G4 Bb4.
        let c = ChordSpec::build(c4(), &words(true, vec![W(Word::Minor), S(7, 0)])).unwrap();
        let got: Vec<_> = c.pitches.iter().map(pitch).collect();
        assert_eq!(got, vec![(0, 0, 4), (2, -2, 4), (4, 0, 4), (6, -2, 4)]);
        // c/g: G3 C4 E4, bass G; c/e: E3 G3 C4.
        let mut w = ChordWords {
            inversion: Some((4, 0)),
            ..ChordWords::default()
        };
        let c = ChordSpec::build(c4(), &w).unwrap();
        let got: Vec<_> = c.pitches.iter().map(pitch).collect();
        assert_eq!(got, vec![(4, 0, 3), (0, 0, 4), (2, 0, 4)]);
        assert_eq!(Harmony::of(&c).bass, Some((4, 0)));
        w.inversion = Some((2, 0));
        let c = ChordSpec::build(c4(), &w).unwrap();
        let got: Vec<_> = c.pitches.iter().map(pitch).collect();
        assert_eq!(got, vec![(2, 0, 3), (4, 0, 3), (0, 0, 4)]);
        // c/f: F is no chord tone, so it is an added bass: F3 C4 E4 G4.
        w.inversion = Some((3, 0));
        let c = ChordSpec::build(c4(), &w).unwrap();
        let got: Vec<_> = c.pitches.iter().map(pitch).collect();
        assert_eq!(got, vec![(3, 0, 3), (0, 0, 4), (2, 0, 4), (4, 0, 4)]);
        let h = Harmony::of(&c);
        assert_eq!(
            (h.kind, h.bass, h.degrees.len()),
            ("major", Some((3, 0)), 0)
        );
    }

    #[test]
    fn note_chords_are_named_from_the_lowest_note() {
        let p = |step, alter, octave| SPitch {
            step,
            alter,
            octave,
        };
        let h = Harmony::of(
            &ChordSpec::from_pitches(&[p(1, 0, 4), p(3, 0, 4), p(5, 0, 4), p(0, 0, 5)]).unwrap(),
        );
        assert_eq!((h.root, h.kind), (Some((1, 0)), "minor-seventh"));
        let h = Harmony::of(
            &ChordSpec::from_pitches(&[p(4, 0, 2), p(6, 0, 2), p(1, 0, 3), p(3, 0, 3)]).unwrap(),
        );
        assert_eq!((h.root, h.kind), (Some((4, 0)), "dominant"));
    }

    #[test]
    fn element_shape() {
        let h = name(&words(true, vec![S(7, 0), S(9, -1)]));
        let el = h.element(true, None, None);
        assert_eq!(el.children[1].name, "kind");
        assert_eq!(el.children[2].name, "degree");
        let nc = Harmony::no_chord().element(true, None, Some(1));
        assert_eq!(
            nc.children[0].children[0].attrs,
            vec![("text", String::new())]
        );
    }
}
