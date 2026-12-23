//! From the MusicXML reading to the .mscx model: measures, voices, chords with MuseScore's
//! pitch spelling, tuplets, beams, graces, spanners with their relative locations, texts and
//! the playback structure (repeats, voltas, markers and jumps).

use std::collections::HashMap;

use crate::error::{refuse, Code, Refusal, R};
use crate::frac::Frac;
use crate::instruments::{self, Template};
use crate::model::*;
use crate::mx::{self, Arp, DirType, Doc, Kind, Pitch, Side, Trem};
use crate::xmlw::escape;

/// Circle-of-fifths position of each step, C D E F G A B.
const FIFTHS: [i32; 7] = [0, 2, 4, -1, 1, 3, 5];
const SEMIS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

fn tpc_of(step: u8, alter: i32) -> i32 {
    14 + FIFTHS[step as usize] + 7 * alter
}

/// MuseScore's spelling without a key: C# Eb F# Ab Bb.
fn default_tpc(pitch: i32) -> i32 {
    [14, 21, 16, 11, 18, 13, 20, 15, 10, 17, 12, 19][pitch.rem_euclid(12) as usize]
}

fn f(n: i64, d: i64) -> Frac {
    Frac::new(n, d).expect("constant fraction")
}

/// MuseScore's duration type and its length.
fn note_type(t: &str) -> R<(&'static str, Frac)> {
    Ok(match t {
        "long" => ("long", Frac::int(4)),
        "breve" => ("breve", Frac::int(2)),
        "whole" => ("whole", Frac::int(1)),
        "half" => ("half", f(1, 2)),
        "quarter" => ("quarter", f(1, 4)),
        "eighth" => ("eighth", f(1, 8)),
        "16th" => ("16th", f(1, 16)),
        "32nd" => ("32nd", f(1, 32)),
        "64th" => ("64th", f(1, 64)),
        "128th" => ("128th", f(1, 128)),
        _ => return refuse(Code::NoteType),
    })
}

fn type_of_len(len: Frac) -> Option<&'static str> {
    [
        "long", "breve", "whole", "half", "quarter", "eighth", "16th", "32nd", "64th", "128th",
    ]
    .into_iter()
    .find(|t| note_type(t).is_ok_and(|(_, l)| l == len))
}

fn dotted(base: Frac, dots: u8) -> R<Frac> {
    if dots > 4 {
        return refuse(Code::NoteType);
    }
    // base * (2 - 1/2^dots)
    let factor = Frac::new((1 << (dots + 1)) - 1, 1 << dots)?;
    base.mul(factor)
}

/// The written values (type, dots) that fill `len` from the largest down: invisible rests
/// for gaps in voice 1.
fn split_rests(mut len: Frac) -> R<Vec<(&'static str, Frac)>> {
    let mut out = Vec::new();
    let mut unit = Frac::int(1);
    while !len.is_zero() {
        if out.len() > 64 {
            return refuse(Code::Duration);
        }
        while unit > len {
            unit = unit.div(Frac::int(2))?;
            if unit < f(1, 128) {
                return refuse(Code::Duration);
            }
        }
        out.push((type_of_len(unit).expect("power of two"), unit));
        len = len.sub(unit)?;
    }
    Ok(out)
}

/// A note's written step, alter and octave (for the accidental rule).
type Written = (u8, i32, i32);

struct MInfo {
    len: Frac,
    nominal: Frac,
    implicit: bool,
    start: Frac,
}

struct Plan {
    staves: usize,
    base: usize,
    voices: HashMap<String, (usize, usize)>,
    drum: bool,
}

fn voice_order(v: &str) -> (u64, String) {
    (v.parse().unwrap_or(u64::MAX), v.to_string())
}

fn plan(p: &mx::Part, base: usize) -> R<Plan> {
    let mut staves = None;
    let mut counts: HashMap<String, Vec<usize>> = HashMap::new();
    let mut drum = false;
    let mut pitched = false;
    // Every clef a percussion clef (and at least one).
    let mut percussion_clefs = None;
    for (i, m) in p.measures.iter().enumerate() {
        for it in &m.items {
            match &it.kind {
                Kind::Attr(a) => {
                    for (_, c) in &a.clefs {
                        let perc = c.sign == "percussion";
                        percussion_clefs = Some(percussion_clefs.unwrap_or(true) && perc);
                    }
                    if let Some(s) = a.staves {
                        match staves {
                            None if i == 0 => staves = Some(s),
                            Some(old) if old == s => {}
                            _ => return refuse(Code::Structure),
                        }
                    }
                }
                Kind::Note(n) => {
                    let c = counts.entry(n.voice.clone()).or_insert_with(|| vec![0; 9]);
                    c[n.staff] += 1;
                    match n.pitch {
                        Pitch::Unpitched { .. } => drum = true,
                        Pitch::Note { .. } => pitched = true,
                        Pitch::Rest { .. } => {}
                    }
                }
                _ => {}
            }
        }
    }
    if drum && pitched {
        return refuse(Code::ChordMix);
    }
    // A DrumStaff of rests has no unpitched note to say so, only its percussion clef: a drum
    // part too (`ariolos-midi` gives it the drum channel).
    let drum = drum || !pitched && percussion_clefs == Some(true);
    let staves = staves.unwrap_or(1);
    let mut per_staff: Vec<Vec<String>> = vec![Vec::new(); staves];
    for (v, c) in &counts {
        let home = (1..c.len())
            .max_by_key(|s| (c[*s], std::cmp::Reverse(*s)))
            .unwrap_or(1);
        if home > staves {
            return refuse(Code::Structure);
        }
        per_staff[home - 1].push(v.clone());
    }
    let mut voices = HashMap::new();
    for (s, vs) in per_staff.iter_mut().enumerate() {
        if vs.len() > 4 {
            return refuse(Code::TooManyVoices);
        }
        vs.sort_by_key(|v| voice_order(v));
        for (i, v) in vs.iter().enumerate() {
            voices.insert(v.clone(), (s, i));
        }
    }
    Ok(Plan {
        staves,
        base,
        voices,
        drum,
    })
}

fn clef_type(c: &mx::Clef, drum: bool) -> R<&'static str> {
    let t = match (c.sign.as_str(), c.line, c.octave) {
        ("G", Some(2) | None, 0) => "G",
        ("G", Some(2) | None, -1) => "G8vb",
        ("G", Some(2) | None, 1) => "G8va",
        ("G", Some(2) | None, 2) => "G15ma",
        ("G", Some(2) | None, -2) => "G15mb",
        ("F", Some(4) | None, 0) => "F",
        ("F", Some(4) | None, -1) => "F8vb",
        ("F", Some(4) | None, 1) => "F8va",
        ("F", Some(4) | None, -2) => "F15mb",
        ("F", Some(4) | None, 2) => "F15ma",
        ("C", Some(1), 0) => "C1",
        ("C", Some(2), 0) => "C2",
        ("C", Some(3) | None, 0) => "C3",
        ("C", Some(4), 0) => "C4",
        ("C", Some(5), 0) => "C5",
        ("percussion", _, 0) => "PERC",
        _ => return refuse(Code::Clef),
    };
    if drum != (t == "PERC") {
        return refuse(Code::Clef);
    }
    Ok(t)
}

/// The diatonic number (octave * 7 + step) of the middle staff line under a clef.
fn middle_line(c: &mx::Clef) -> i32 {
    let (clef_note, line) = match c.sign.as_str() {
        "G" => (4 * 7 + 4, c.line.unwrap_or(2)),
        "F" => (3 * 7 + 3, c.line.unwrap_or(4)),
        "C" => (4 * 7, c.line.unwrap_or(3)),
        _ => (4 * 7 + 6, 3),
    };
    clef_note + 2 * (3 - line) + 7 * c.octave
}

/// Interval in fifths of a transposition: tpc(concert) = tpc(written) + this.
fn fifths_of(t: mx::Transpose) -> i32 {
    7 * (t.chromatic + 12 * t.octave) - 12 * (t.diatonic + 7 * t.octave)
}

fn totals(t: mx::Transpose) -> (i32, i32) {
    (t.diatonic + 7 * t.octave, t.chromatic + 12 * t.octave)
}

fn key_alter(fifths: i32, step: u8) -> i32 {
    const SHARPS: [u8; 7] = [3, 0, 4, 1, 5, 2, 6];
    const FLATS: [u8; 7] = [6, 2, 5, 1, 4, 0, 3];
    if fifths > 0 && SHARPS[..fifths as usize].contains(&step) {
        1
    } else if fifths < 0 && FLATS[..(-fifths) as usize].contains(&step) {
        -1
    } else {
        0
    }
}

fn accidental_subtype(v: &str) -> R<&'static str> {
    Ok(match v {
        "sharp" => "accidentalSharp",
        "flat" => "accidentalFlat",
        "natural" => "accidentalNatural",
        "double-sharp" => "accidentalDoubleSharp",
        "sharp-sharp" => "accidentalSharpSharp",
        "flat-flat" => "accidentalDoubleFlat",
        "natural-sharp" => "accidentalNaturalSharp",
        "natural-flat" => "accidentalNaturalFlat",
        "triple-sharp" => "accidentalTripleSharp",
        "triple-flat" => "accidentalTripleFlat",
        _ => return refuse(Code::Microtone),
    })
}

fn notehead(h: &mx::Head) -> R<(Option<&'static str>, Option<&'static str>)> {
    let head = match h.value.as_str() {
        "normal" | "" => None,
        "x" => Some("cross"),
        "circle-x" => Some("xcircle"),
        "diamond" => Some("diamond"),
        "triangle" => Some("triangle-up"),
        "slash" => Some("slash"),
        _ => return refuse(Code::Notehead),
    };
    Ok((head, h.hollow.then_some("half")))
}

/// The markup of a text direction: escaped, in italic or bold.
fn rich(text: &str, italic: bool, bold: bool) -> String {
    let mut s = escape(text);
    if italic {
        s = format!("<i>{s}</i>");
    }
    if bold {
        s = format!("<b>{s}</b>");
    }
    s
}

fn play_technique(text: &str) -> Option<&'static str> {
    match text.trim().trim_end_matches('.').to_lowercase().as_str() {
        "pizz" | "pizzicato" => Some("pizzicato"),
        "arco" => Some("natural"),
        _ => None,
    }
}

const DYNAMICS: &[&str] = &[
    "pppppp", "ppppp", "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff", "fffff",
    "ffffff", "fp", "pf", "sf", "sfz", "sff", "sffz", "sfp", "sfpp", "rfz", "rf", "fz", "m", "r",
    "s", "z", "n",
];

/// A position for a spanner end or a voice-level element: (measure, tick), a tick at the
/// end of a measure moved to the start of the next one.
fn settle(ms: &[MInfo], m: usize, tick: Frac) -> (usize, Frac) {
    if tick >= ms[m].len && m + 1 < ms.len() {
        (m + 1, Frac::ZERO)
    } else {
        (m, tick)
    }
}

fn loc(from: (usize, Frac), to: (usize, Frac)) -> R<Loc> {
    Ok(Loc {
        measures: to.0 as i64 - from.0 as i64,
        fractions: to.1.sub(from.1)?,
        grace: None,
        notes: 0,
    })
}

fn neg(l: Loc, grace: Option<usize>) -> Loc {
    Loc {
        measures: -l.measures,
        fractions: l.fractions.neg(),
        grace,
        notes: -l.notes,
    }
}

/// A voice-level spanner: its start and end on one track.
struct VSpan {
    track: (usize, usize),
    start: (usize, Frac),
    end: Option<(usize, Frac)>,
    inner: SpanInner,
}

/// A musical event of a part with its place, for slurs, ties, glissandi and trill lines.
#[derive(Clone, Copy)]
struct At {
    chord: usize,
    note: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JumpKind {
    Segno,
    Coda,
    ToCoda,
    Fine,
    DaCapo,
    DalSegno,
}

struct JumpEv {
    kind: JumpKind,
    id: String,
    m: usize,
    tick: Frac,
    text: Option<String>,
    sign: bool,
}

struct Builder<'d> {
    doc: &'d Doc,
    ms: Vec<MInfo>,
    staves: Vec<Vec<OutMeasure>>,
    chords: Vec<ChordOut>,
    parts: Vec<OutPart>,
    seq: usize,
    vspans: Vec<VSpan>,
    jumps: Vec<JumpEv>,
    mmrests: bool,
    /// Measures after the first of a LilyPond multi-measure rest (`R1*3` compressed).
    mm_continued: Vec<bool>,
    /// (measure, tick) of rehearsal marks and tempo marks already written (system texts).
    system_texts: Vec<(usize, Frac, String)>,
    /// (measure, tick) of a "Fine" text that is the Fine of a D.C./D.S. al Fine ([`text_fine`]).
    text_fine: Option<(usize, Frac)>,
}

impl<'d> Builder<'d> {
    fn push(&mut self, staff: usize, voice: usize, m: usize, tick: Frac, rank: u8, kind: ElKind) {
        self.seq += 1;
        self.staves[staff][m].voices[voice].push(El {
            tick,
            rank,
            seq: self.seq,
            kind,
        });
    }

    fn abs(&self, chord: usize) -> R<Frac> {
        let c = &self.chords[chord];
        self.ms[c.measure].start.add(c.tick)
    }
}

fn measure_table(doc: &Doc) -> R<Vec<MInfo>> {
    let n = doc.parts[0].measures.len();
    if doc.parts.iter().any(|p| p.measures.len() != n) {
        return refuse(Code::PartMeasures);
    }
    let mut times: Vec<Option<mx::Time>> = vec![None; doc.parts.len()];
    let mut out: Vec<MInfo> = Vec::with_capacity(n);
    let mut start = Frac::ZERO;
    for i in 0..n {
        let mut len = Frac::ZERO;
        let mut implicit = false;
        for (pi, p) in doc.parts.iter().enumerate() {
            let m = &p.measures[i];
            for it in &m.items {
                if let Kind::Attr(a) = &it.kind {
                    if let Some(t) = a.time {
                        if !it.tick.is_zero() {
                            return refuse(Code::Time);
                        }
                        times[pi] = Some(t);
                    }
                }
            }
            len = len.max(m.end);
            implicit |= m.implicit;
        }
        let Some(t) = times[0] else {
            return refuse(Code::Time);
        };
        if times
            .iter()
            .any(|x| x.map(|x| (x.beats, x.beat_type)) != Some((t.beats, t.beat_type)))
        {
            return refuse(Code::Time);
        }
        let nominal = Frac::new(t.beats as i64, t.beat_type as i64)?;
        if len.is_zero() {
            len = nominal;
        }
        out.push(MInfo {
            len,
            nominal,
            implicit,
            start,
        });
        start = start.add(len)?;
    }
    Ok(out)
}

pub fn build(doc: &Doc) -> R<Out> {
    let ms = measure_table(doc)?;
    let mut plans = Vec::new();
    let mut base = 0;
    for p in &doc.parts {
        let pl = plan(p, base)?;
        base += pl.staves;
        plans.push(pl);
    }
    if base > 400 {
        return refuse(Code::Limit);
    }
    let nm = ms.len();
    let mut b = Builder {
        doc,
        staves: (0..base)
            .map(|_| (0..nm).map(|_| OutMeasure::default()).collect())
            .collect(),
        ms,
        chords: Vec::new(),
        parts: Vec::new(),
        seq: 0,
        vspans: Vec::new(),
        jumps: Vec::new(),
        mmrests: false,
        mm_continued: vec![false; nm],
        system_texts: Vec::new(),
        text_fine: None,
    };
    b.text_fine = text_fine(doc, &b.ms);
    for (pi, p) in doc.parts.iter().enumerate() {
        part(&mut b, pi, p, &plans[pi])?;
    }
    brackets(&mut b, &plans);
    mm_rest_breaks(&mut b);
    structure(&mut b)?;
    jumps(&mut b)?;
    let vspans = std::mem::take(&mut b.vspans);
    for s in vspans {
        place_vspan(&mut b, s)?;
    }
    for s in 0..b.staves.len() {
        for m in 0..nm {
            finish_measure(&mut b, s, m)?;
        }
    }
    let mut meta = Vec::new();
    let vbox = header(doc, &mut meta);
    for (i, m) in b.ms.iter().enumerate() {
        let len = (m.len != m.nominal).then_some(m.len);
        for (s, st) in b.staves.iter_mut().enumerate() {
            st[i].len = len;
            // A measure property MuseScore writes in the first staff only.
            st[i].irregular = m.implicit && s == 0;
        }
    }
    Ok(Out {
        meta,
        vbox,
        parts: b.parts,
        staves: b.staves,
        chords: b.chords,
        mmrests: b.mmrests,
    })
}

/// Once the style makes multi-measure rests, MuseScore joins every run of empty measures into
/// one, while LilyPond compresses only its own `R1*n` and prints `R1 | R1` or `r1 | r1` as
/// single rests. Every empty measure that does not continue a LilyPond rest therefore breaks
/// the rest before it (`breakMultiMeasureRest`, a measure property in the first staff), so
/// `R1*3 R1*2` stay two rests too; a measure with notes is never part of one.
fn mm_rest_breaks(b: &mut Builder) {
    if !b.mmrests {
        return;
    }
    let mut filled = vec![false; b.ms.len()];
    for c in b.chords.iter().filter(|c| !c.rest) {
        filled[c.measure] = true;
    }
    for st in &b.staves {
        for (mi, m) in st.iter().enumerate() {
            if m.voices
                .iter()
                .flatten()
                .any(|e| matches!(e.kind, ElKind::MeasureRepeat { .. }))
            {
                filled[mi] = true;
            }
        }
    }
    for ((m, continued), filled) in b.staves[0].iter_mut().zip(&b.mm_continued).zip(filled) {
        m.break_mm_rest = !continued && !filled;
    }
}

/// A direction of words only, "Fine" (LilyPond's `\textEndMark "Fine"`).
fn is_fine_text(d: &mx::Dir) -> bool {
    d.sound.is_none()
        && matches!(&d.types[..], [DirType::Words { text, .. }]
            if text.trim().trim_end_matches('.').eq_ignore_ascii_case("fine"))
}

/// The place of the Fine a D.C. or D.S. "al Fine" names when the MusicXML has no Fine sound
/// but one "Fine" text at a bar line (the exporter writes `\jump "D.C. al Fine"` as a
/// `dacapo` sound and `\textEndMark "Fine"` as words only): MuseScore then plays to that
/// Fine, as the jump's words say, instead of to the end.
fn text_fine(doc: &Doc, ms: &[MInfo]) -> Option<(usize, Frac)> {
    let p = doc.parts.first()?;
    let mut al_fine = false;
    let mut candidates = Vec::new();
    for (mi, m) in p.measures.iter().enumerate() {
        for it in &m.items {
            let (sound, words) = match &it.kind {
                Kind::Sound(s) => (Some(&**s), String::new()),
                Kind::Dir(d) => {
                    if is_fine_text(d) && (it.tick == ms[mi].len || (it.tick.is_zero() && mi > 0)) {
                        candidates.push((mi, it.tick));
                    }
                    let words: Vec<&str> = d
                        .types
                        .iter()
                        .filter_map(|t| match t {
                            DirType::Words { text, .. } => Some(text.as_str()),
                            _ => None,
                        })
                        .collect();
                    (d.sound.as_ref(), words.join(" ").to_lowercase())
                }
                _ => (None, String::new()),
            };
            let Some(s) = sound else { continue };
            if s.fine {
                return None;
            }
            if (s.dacapo || s.dalsegno.is_some()) && words.contains("fine") {
                al_fine = true;
            }
        }
    }
    match candidates[..] {
        [one] if al_fine => Some(one),
        _ => None,
    }
}

/// Per part: the instrument, then every measure's notes and directions.
#[allow(clippy::too_many_lines)]
fn part(b: &mut Builder, pi: usize, p: &mx::Part, pl: &Plan) -> R<()> {
    let instr_index = |id: &str| p.instruments.iter().position(|i| i.id == id);
    // The first instrument: a <sound><midi-instrument> at the start, else the first note's.
    let first_instr = p.measures[0]
        .items
        .iter()
        .filter(|it| it.tick.is_zero())
        .find_map(|it| match &it.kind {
            Kind::Sound(s) => s.midi_instrument.clone(),
            Kind::Dir(d) => d.sound.as_ref().and_then(|s| s.midi_instrument.clone()),
            _ => None,
        })
        .or_else(|| {
            p.measures.iter().find_map(|m| {
                m.items.iter().find_map(|it| match &it.kind {
                    Kind::Note(n) => n.instrument.clone(),
                    _ => None,
                })
            })
        });
    let mut current = match &first_instr {
        Some(id) if !pl.drum => Some(instr_index(id).ok_or_else(|| Refusal::new(Code::Structure))?),
        _ => (!p.instruments.is_empty()).then_some(0),
    };
    let mut transpose = mx::Transpose::default();
    for it in &p.measures[0].items {
        if let Kind::Attr(a) = &it.kind {
            if it.tick.is_zero() {
                if let Some(t) = staff_transpose(&a.transpose, pl.staves)? {
                    transpose = t;
                }
            }
        }
    }
    let mut instr = instrument_out(p, pl, current, transpose)?;
    let mut staff_lines = vec![5u32; pl.staves];
    for it in &p.measures[0].items {
        if let Kind::Attr(a) = &it.kind {
            for (s, l) in &a.staff_lines {
                if *s == 0 || *s > pl.staves {
                    return refuse(Code::Structure);
                }
                staff_lines[s - 1] = *l;
            }
        }
    }
    if staff_lines.iter().any(|l| !(1..=5).contains(l)) {
        return refuse(Code::StaffLines);
    }
    // The exporter's RhythmicStaff: one line and a hidden clef. LilyPond prints its notes on
    // the line whatever their pitch, stems up, without accidentals and key signatures; the
    // MIDI plays their pitches.
    let mut rhythmic = vec![false; pl.staves];
    for it in p.measures[0].items.iter().filter(|it| it.tick.is_zero()) {
        if let Kind::Attr(a) = &it.kind {
            for (s, c) in &a.clefs {
                if !pl.drum && !c.visible && (1..=pl.staves).contains(s) && staff_lines[s - 1] == 1
                {
                    rhythmic[s - 1] = true;
                }
            }
        }
    }

    let nstaff = pl.staves;
    let first_chord = b.chords.len();
    let first_vspan = b.vspans.len();
    let mut drums: HashMap<u8, DrumOut> = HashMap::new();
    let mut key: Option<mx::Key> = None;
    let mut clefs: Vec<Option<mx::Clef>> = vec![None; nstaff];
    let mut header_clefs: Vec<Option<&'static str>> = vec![None; nstaff];
    let mut repeat: Option<(u32, usize)> = None;
    let mut slur_events: Vec<(Side, u32, At)> = Vec::new();
    let mut tie_starts: Vec<(At, i32)> = Vec::new();
    let mut tie_stops: Vec<(At, i32)> = Vec::new();
    let mut gliss: Vec<(Side, u32, At)> = Vec::new();
    let mut wavy: Vec<(Side, u32, At, Option<bool>)> = Vec::new();
    let mut open_dir: HashMap<(u8, u32), usize> = HashMap::new();
    let mut pedal_open: Option<(usize, bool, bool)> = None;
    let mut stanzas: HashMap<(String, u32), Option<String>> = HashMap::new();

    for (mi, m) in p.measures.iter().enumerate() {
        let len = b.ms[mi].len;
        // Measure repeats (percent signs) hold no notes in MuseScore.
        for it in &m.items {
            if let Kind::Attr(a) = &it.kind {
                if let Some(n) = a.multirest.filter(|n| *n > 0) {
                    // MuseScore makes the multi-measure rests from the style
                    // ([`mm_rest_breaks`]); these measures continue LilyPond's rest.
                    b.mmrests = true;
                    let end = (mi + n as usize).min(b.mm_continued.len());
                    for c in &mut b.mm_continued[(mi + 1).min(end)..end] {
                        *c = true;
                    }
                }
                match a.measure_repeat {
                    Some((true, n)) => {
                        if !(1..=2).contains(&n) || repeat.is_some() || !it.tick.is_zero() {
                            return refuse(Code::MeasureRepeat);
                        }
                        repeat = Some((n, mi));
                    }
                    Some((false, _)) => repeat = None,
                    None => {}
                }
            }
        }
        let repeated = repeat.map(|(n, first)| (n, (mi - first) as u32 % n + 1));

        // Attributes: keys, transpositions, then instrument changes, clefs and times.
        let ats: Vec<(Frac, &mx::Attr)> = m
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                Kind::Attr(a) => Some((it.tick, &**a)),
                _ => None,
            })
            .collect();
        let mut new_transpose = None;
        let mut key_written = false;
        for (tick, a) in &ats {
            if let Some(k) = a.key {
                if !tick.is_zero() {
                    return refuse(Code::Key);
                }
                key = Some(k);
                key_written = true;
            }
            if let Some(t) = staff_transpose(&a.transpose, nstaff)? {
                if !tick.is_zero() {
                    return refuse(Code::Transposition);
                }
                if t != transpose {
                    new_transpose = Some(t);
                }
            }
        }
        let mut changes: Vec<(Frac, usize)> = Vec::new();
        if !pl.drum {
            for it in &m.items {
                let s = match &it.kind {
                    Kind::Sound(s) => Some(&**s),
                    Kind::Dir(d) => d.sound.as_ref(),
                    _ => None,
                };
                let Some(id) = s.and_then(|s| s.midi_instrument.as_deref()) else {
                    continue;
                };
                let i = instr_index(id).ok_or_else(|| Refusal::new(Code::Structure))?;
                if Some(i) == current {
                    continue;
                }
                current = Some(i);
                if mi == 0 && it.tick.is_zero() {
                    continue;
                }
                changes.push((it.tick, i));
            }
        }
        if let Some(t) = new_transpose {
            if mi > 0 && !changes.iter().any(|c| c.0.is_zero()) {
                return refuse(Code::Transposition);
            }
            transpose = t;
        }
        if mi == 0 && !changes.is_empty() {
            return refuse(Code::Instrument);
        }
        for (tick, i) in &changes {
            let io = instrument_out(p, pl, Some(*i), transpose)?;
            let text = p.instruments[*i].name.clone().unwrap_or_default();
            b.push(
                pl.base,
                0,
                mi,
                *tick,
                rank::CHANGE,
                ElKind::InstrumentChange(Box::new(io), text),
            );
        }
        if mi == 0 {
            instr = instrument_out(p, pl, current, transpose)?;
        }
        let k = key.unwrap_or(mx::Key {
            fifths: 0,
            mode: None,
        });
        let shift = fifths_of(transpose);
        if mi == 0 || key_written {
            for s in 0..nstaff {
                push_key(b, pl, s, mi, k, shift)?;
            }
        }
        for (tick, a) in &ats {
            for (s, c) in &a.clefs {
                if *s == 0 || *s > nstaff {
                    return refuse(Code::Structure);
                }
                let ty = clef_type(c, pl.drum)?;
                let header = mi == 0 && tick.is_zero() && header_clefs[s - 1].is_none();
                if header {
                    header_clefs[s - 1] = Some(ty);
                }
                if header || clefs[s - 1].as_ref() != Some(c) {
                    b.push(
                        pl.base + s - 1,
                        0,
                        mi,
                        *tick,
                        rank::CLEF,
                        ElKind::Clef {
                            ty,
                            header,
                            visible: c.visible,
                        },
                    );
                }
                clefs[s - 1] = Some(c.clone());
            }
            if let Some(t) = a.time {
                for s in 0..nstaff {
                    b.push(
                        pl.base + s,
                        0,
                        mi,
                        Frac::ZERO,
                        rank::TIME,
                        ElKind::TimeSig {
                            n: t.beats,
                            d: t.beat_type,
                            symbol: t.symbol,
                            visible: t.visible,
                        },
                    );
                }
            }
        }
        if mi == 0 {
            for s in 0..nstaff {
                if header_clefs[s].is_some() {
                    continue;
                }
                let (ty, sign) = if pl.drum {
                    ("PERC", "percussion")
                } else {
                    ("G", "G")
                };
                header_clefs[s] = Some(ty);
                clefs[s] = Some(mx::Clef {
                    sign: sign.into(),
                    line: None,
                    octave: 0,
                    visible: true,
                });
                b.push(
                    pl.base + s,
                    0,
                    0,
                    Frac::ZERO,
                    rank::CLEF,
                    ElKind::Clef {
                        ty,
                        header: true,
                        visible: true,
                    },
                );
            }
        }

        // Chords per voice in document order: a chord member joins the note before it.
        let mut raw: Vec<(String, Vec<Vec<usize>>)> = Vec::new();
        let mut last_voice: Option<&str> = None;
        for (idx, it) in m.items.iter().enumerate() {
            let Kind::Note(n) = &it.kind else { continue };
            let slot = match raw.iter().position(|(v, _)| *v == n.voice) {
                Some(s) => s,
                None => {
                    raw.push((n.voice.clone(), Vec::new()));
                    raw.len() - 1
                }
            };
            if n.chord {
                if last_voice != Some(n.voice.as_str()) {
                    return refuse(Code::Structure);
                }
                raw[slot]
                    .1
                    .last_mut()
                    .ok_or_else(|| Refusal::new(Code::Structure))?
                    .push(idx);
            } else {
                raw[slot].1.push(vec![idx]);
            }
            last_voice = Some(n.voice.as_str());
        }

        let mut acc_notes: Vec<AccNote> = Vec::new();
        let mut measure_chords: Vec<usize> = Vec::new();
        for (voice, chords) in &raw {
            let &(home, vi) = pl
                .voices
                .get(voice)
                .ok_or_else(|| Refusal::new(Code::Structure))?;
            let staff = pl.base + home;
            let mut cursor = Frac::ZERO;
            let mut pending: Vec<usize> = Vec::new();
            let mut last_main: Option<usize> = None;
            // (actual, normal, first chord, written sum, bracket open, a member shown)
            let mut tuplet: Option<(u32, u32, usize, Frac, bool, bool)> = None;
            for idxs in chords {
                let tick = m.items[idxs[0]].tick;
                let notes: Vec<&mx::Note> = idxs
                    .iter()
                    .map(|i| match &m.items[*i].kind {
                        Kind::Note(n) => &**n,
                        _ => unreachable!("indexes of notes"),
                    })
                    .collect();
                let n0 = notes[0];
                if n0.staff > nstaff {
                    return refuse(Code::Structure);
                }
                if notes.iter().any(|n| n.staff != n0.staff) {
                    return refuse(Code::ChordMix);
                }
                let is_rest = matches!(n0.pitch, Pitch::Rest { .. });
                if notes.len() > 1 && notes.iter().any(|n| matches!(n.pitch, Pitch::Rest { .. })) {
                    return refuse(Code::ChordMix);
                }
                if repeated.is_some()
                    && notes.iter().any(|n| {
                        !n.slurs.is_empty()
                            || n.tie_start
                            || n.tie_stop
                            || !n.lyrics.is_empty()
                            || !n.gliss.is_empty()
                            || !n.wavy.is_empty()
                            || n.grace.is_some()
                    })
                {
                    return refuse(Code::MeasureRepeat);
                }
                let clef = clefs[n0.staff - 1]
                    .clone()
                    .ok_or_else(|| Refusal::new(Code::Clef))?;
                let id = b.chords.len();
                let mut c = new_chord(staff, vi, mi, tick);
                c.staff_move = n0.staff as i32 - 1 - home as i32;
                c.visible = n0.visible;
                let on_line = rhythmic[n0.staff - 1];
                c.stem = match n0.stem.as_deref() {
                    Some("up") => Some("up"),
                    Some("down") => Some("down"),
                    _ if on_line && !is_rest => Some("up"),
                    _ => None,
                };
                for n in &notes {
                    for a in &n.artics {
                        if !c.artics.contains(a) {
                            c.artics.push(a);
                        }
                    }
                    for o in &n.ornaments {
                        if !c.ornaments.contains(o) {
                            c.ornaments.push(o);
                        }
                    }
                    if n.fermata.is_some() {
                        c.fermata = n.fermata;
                    }
                    if n.breath.is_some() {
                        c.breath = n.breath;
                    }
                    for cl in &n.chordlines {
                        if !c.chordlines.contains(cl) {
                            c.chordlines.push(*cl);
                        }
                    }
                    for l in &n.lyrics {
                        // `\set stanza`: LilyPond prints the verse's name before its first
                        // syllable; MuseScore has no stanza element, so it opens the text.
                        let named = stanzas.entry((n.voice.clone(), l.number)).or_default();
                        let sung = !l.text.trim().is_empty();
                        let text = match &l.name {
                            Some(name)
                                if sung
                                    && !name.trim().is_empty()
                                    && named.as_ref() != Some(name) =>
                            {
                                format!("{name} {}", l.text)
                            }
                            _ => l.text.clone(),
                        };
                        // Empty syllables hold their note but consume no printed label.
                        if sung {
                            named.clone_from(&l.name);
                        }
                        c.lyrics.push(LyricOut {
                            no: l.number - 1,
                            syllabic: match l.syllabic.as_deref() {
                                None | Some("single") => None,
                                Some("begin") => Some("begin"),
                                Some("middle") => Some("middle"),
                                Some("end") => Some("end"),
                                Some(_) => return refuse(Code::Lyric),
                            },
                            ticks: l.extend.then_some(Frac::ZERO),
                            text,
                            above: l.above,
                        });
                    }
                }
                if notes.iter().any(|n| n.trill_mark) && notes.iter().all(|n| n.wavy.is_empty()) {
                    c.ornaments.insert(0, "ornamentTrill");
                }
                match notes.iter().find_map(|n| n.arpeggio.as_ref()) {
                    Some(Arp::Roll { up, numbered }) => {
                        let sub = match up {
                            None => 0,
                            Some(true) => 1,
                            Some(false) => 2,
                        };
                        c.arpeggio = Some((sub, if *numbered { None } else { Some(0) }));
                    }
                    Some(Arp::Bracket) => c.arpeggio = Some((3, None)),
                    None => {}
                }

                // A rest carries only a fermata and a breath in MuseScore.
                if is_rest
                    && (!c.artics.is_empty()
                        || !c.ornaments.is_empty()
                        || !c.lyrics.is_empty()
                        || !c.chordlines.is_empty()
                        || c.arpeggio.is_some()
                        || notes
                            .iter()
                            .any(|n| n.tremolo.is_some() || !n.fingerings.is_empty()))
                {
                    return refuse(Code::RestMarks);
                }
                // Notes with MuseScore's pitch and spelling, low to high.
                let mut outs: Vec<(NoteOut, &mx::Note, Option<Written>)> = Vec::new();
                for n in &notes {
                    match n.pitch {
                        Pitch::Rest { measure, display } => {
                            c.rest = true;
                            if let Some((st, oc)) = display {
                                let whole = measure
                                    || matches!(
                                        n.ntype.as_deref(),
                                        Some("whole" | "breve" | "long") | None
                                    );
                                // Voices 2-4 place their rests themselves in MuseScore.
                                if vi == 0 {
                                    if whole {
                                        return refuse(Code::RestPosition);
                                    }
                                    let y =
                                        (middle_line(&clef) - (oc * 7 + st as i32)) as f64 / 2.0;
                                    c.rest_offset = Some(y);
                                }
                            }
                        }
                        Pitch::Note {
                            step,
                            alter,
                            octave,
                        } => {
                            let written = (octave + 1) * 12 + SEMIS[step as usize] + alter;
                            let pitch = written + totals(transpose).1;
                            let tpc2 = tpc_of(step, alter);
                            let tpc = tpc2 + shift;
                            if !(0..=127).contains(&pitch)
                                || !(-1..=33).contains(&tpc)
                                || !(-1..=33).contains(&tpc2)
                            {
                                return refuse(Code::PitchRange);
                            }
                            let mut no = new_note(pitch, tpc, (shift != 0).then_some(tpc2));
                            note_details(&mut no, n)?;
                            no.fixed = on_line;
                            // No accidentals on a RhythmicStaff.
                            let written = (!on_line).then_some((step, alter, octave));
                            outs.push((no, n, written));
                        }
                        Pitch::Unpitched { step, octave } => {
                            let ins = n
                                .instrument
                                .as_deref()
                                .and_then(instr_index)
                                .map(|i| &p.instruments[i])
                                .ok_or_else(|| Refusal::new(Code::DrumNote))?;
                            let pitch =
                                ins.unpitched.ok_or_else(|| Refusal::new(Code::DrumNote))?;
                            if pitch > 127 {
                                return refuse(Code::DrumNote);
                            }
                            let lines = staff_lines[n0.staff - 1] as i32;
                            let line = (30 + 2 * (lines - 1)) - (octave * 7 + step as i32);
                            let mut no = new_note(pitch as i32, default_tpc(pitch as i32), None);
                            note_details(&mut no, n)?;
                            let stem = match n0.stem.as_deref() {
                                Some("up") => 1,
                                Some("down") => 2,
                                _ => 0,
                            };
                            match drums.get_mut(&pitch) {
                                Some(d) => {
                                    if d.line != line {
                                        return refuse(Code::DrumNote);
                                    }
                                    if d.stem != stem {
                                        d.stem = 0;
                                    }
                                }
                                None => {
                                    drums.insert(
                                        pitch,
                                        DrumOut {
                                            pitch,
                                            head: no.head.unwrap_or("normal"),
                                            line,
                                            name: ins.name.clone().unwrap_or_default(),
                                            stem,
                                        },
                                    );
                                }
                            }
                            outs.push((no, n, None));
                        }
                    }
                }
                outs.sort_by_key(|(no, _, w)| (no.pitch, w.map(|(s, _, o)| o * 7 + s as i32)));

                // Durations, graces, tuplets.
                let dur = n0.dur;
                if let Some(g) = &n0.grace {
                    if is_rest {
                        return refuse(Code::GraceUnattached);
                    }
                    let (name, base) = note_type(n0.ntype.as_deref().unwrap_or(""))?;
                    let marker = match (g.after, name, g.slash) {
                        (false, "eighth", true) => "acciaccatura",
                        (false, "eighth", false) => "appoggiatura",
                        (false, "quarter", false) => "grace4",
                        (false, "16th", false) => "grace16",
                        (false, "32nd", false) => "grace32",
                        (true, "eighth", false) => "grace8after",
                        (true, "16th", false) => "grace16after",
                        (true, "32nd", false) => "grace32after",
                        _ => return refuse(Code::GraceType),
                    };
                    dotted(base, n0.dots)?;
                    c.dur_type = name;
                    c.dots = n0.dots;
                    c.beam = beam_mode(n0, name, false);
                    if g.after {
                        let main = last_main.ok_or_else(|| Refusal::new(Code::GraceUnattached))?;
                        let index = b.chords[main]
                            .graces
                            .iter()
                            .filter(|g| b.chords[**g].grace.is_some_and(|x| x.2))
                            .count();
                        c.grace = Some((marker, index, true));
                        c.tick = b.chords[main].tick;
                        b.chords[main].graces.push(id);
                    } else {
                        c.grace = Some((marker, pending.len(), false));
                        pending.push(id);
                    }
                } else {
                    if tick < cursor {
                        return refuse(Code::VoiceOverlap);
                    }
                    let end = tick.add(dur)?;
                    if end > len {
                        return refuse(Code::OverfullMeasure);
                    }
                    cursor = end;
                    c.actual = dur;
                    let tremolo = notes.iter().find_map(|n| n.tremolo.as_ref());
                    let tremolo_pair = matches!(tremolo, Some(Trem::Start(_) | Trem::Stop));
                    if matches!(n0.pitch, Pitch::Rest { measure: true, .. }) && n0.ntype.is_none() {
                        c.dur_type = "measure";
                        c.duration = Some(dur);
                    } else {
                        let ty = n0
                            .ntype
                            .as_deref()
                            .ok_or_else(|| Refusal::new(Code::NoteType))?;
                        let (name, base) = note_type(ty)?;
                        c.dur_type = name;
                        c.dots = n0.dots;
                        let written = dotted(base, n0.dots)?;
                        // Tuplets: a bracket opens one; it closes once its bracket has and its
                        // notes fill whole base notes (LilyPond's hidden skips can complete a
                        // tuplet after its bracket); time-modified notes without a bracket
                        // group the same way.
                        let starts = notes.iter().any(|n| n.tuplets.contains(&Side::Start));
                        let stops = notes.iter().any(|n| n.tuplets.contains(&Side::Stop));
                        let expected = match n0.time_mod {
                            Some((ta, tn)) if tremolo_pair => {
                                c.duration = Some(dur);
                                written.mul(Frac::new(tn as i64, ta as i64)?)?
                            }
                            None => {
                                if tuplet.is_some() || starts || stops {
                                    return refuse(Code::TupletShape);
                                }
                                written
                            }
                            Some((ta, tn)) => {
                                if starts {
                                    if tuplet.is_some() {
                                        return refuse(Code::TupletNested);
                                    }
                                    tuplet = Some((ta, tn, id, Frac::ZERO, true, false));
                                } else if tuplet.is_none() {
                                    tuplet = Some((ta, tn, id, Frac::ZERO, false, false));
                                }
                                let t = tuplet.as_mut().expect("open tuplet");
                                if (t.0, t.1) != (ta, tn) {
                                    return refuse(Code::TupletNested);
                                }
                                t.3 = t.3.add(written)?;
                                t.5 |= n0.visible;
                                if stops {
                                    if !t.4 {
                                        return refuse(Code::TupletShape);
                                    }
                                    t.4 = false;
                                }
                                if !t.4 {
                                    if let Some(base) = type_of_len(t.3.div(Frac::int(ta as i64))?)
                                    {
                                        let first = t.2;
                                        // A tuplet of hidden skips is hidden too.
                                        let out = TupletOut {
                                            normal: tn,
                                            actual: ta,
                                            base,
                                            visible: t.5,
                                        };
                                        if first == id {
                                            c.tuplet = Some(out);
                                        } else {
                                            b.chords[first].tuplet = Some(out);
                                        }
                                        c.tuplet_end = true;
                                        tuplet = None;
                                    }
                                }
                                written.mul(Frac::new(tn as i64, ta as i64)?)?
                            }
                        };
                        if expected != dur {
                            return refuse(Code::Duration);
                        }
                        c.beam = beam_mode(n0, name, is_rest);
                    }
                    match tremolo {
                        Some(Trem::Single(k)) => {
                            c.tremolo = Some((false, tremolo_name(*k, false)?))
                        }
                        Some(Trem::Start(k)) => c.tremolo = Some((true, tremolo_name(*k, true)?)),
                        _ => {}
                    }
                    c.graces = std::mem::take(&mut pending);
                    if is_rest && !c.graces.is_empty() {
                        return refuse(Code::GraceUnattached);
                    }
                    for g in &c.graces {
                        b.chords[*g].tick = tick;
                    }
                    last_main = Some(id);
                }

                // Spanner ends and the accidental rule's view of each note.
                let order = match c.grace {
                    None => (c.tick, 1u8, 0usize),
                    Some((_, i, false)) => (c.tick, 0, i),
                    Some((_, i, true)) => (c.tick, 2, i),
                };
                for (ni, (no, n, written)) in outs.iter().enumerate() {
                    let at = At {
                        chord: id,
                        note: ni,
                    };
                    slur_events.extend(n.slurs.iter().map(|(sd, num)| (*sd, *num, at)));
                    gliss.extend(n.gliss.iter().map(|(sd, num)| (*sd, *num, at)));
                    wavy.extend(
                        n.wavy
                            .iter()
                            .map(|(sd, num)| (*sd, *num, at, n.trill_placement)),
                    );
                    if n.tie_start {
                        tie_starts.push((at, no.pitch));
                    }
                    if n.tie_stop {
                        tie_stops.push((at, no.pitch));
                    }
                    if let Some((step, alter, octave)) = written {
                        acc_notes.push(AccNote {
                            staff: pl.base + n0.staff - 1,
                            order,
                            chord: id,
                            note: ni,
                            line: octave * 7 + *step as i32,
                            step: *step,
                            alter: *alter,
                            printed: n
                                .accidental
                                .as_ref()
                                .map(|a| (a.value.clone(), a.cautionary, a.parentheses, a.bracket)),
                        });
                    }
                }
                if is_rest {
                    let at = At { chord: id, note: 0 };
                    slur_events.extend(n0.slurs.iter().map(|(sd, num)| (*sd, *num, at)));
                    wavy.extend(
                        n0.wavy
                            .iter()
                            .map(|(sd, num)| (*sd, *num, at, n0.trill_placement)),
                    );
                }
                let grace = c.grace.is_some();
                c.notes = outs.into_iter().map(|(no, _, _)| no).collect();
                b.chords.push(c);
                if !grace {
                    b.push(staff, vi, mi, tick, rank::CHORD, ElKind::Chord(id));
                }
                measure_chords.push(id);
            }
            if !pending.is_empty() {
                return refuse(Code::GraceUnattached);
            }
            if tuplet.is_some() {
                return refuse(Code::TupletShape);
            }
        }
        accidentals(b, &mut acc_notes, k)?;
        connect_arpeggios(b, &measure_chords);
        directions(b, pi, p, pl, mi, &mut open_dir, &mut pedal_open)?;

        if let Some((n, pos)) = repeated {
            for s in 0..nstaff {
                let st = pl.base + s;
                for v in 0..4 {
                    b.staves[st][mi].voices[v].retain(|e| !matches!(e.kind, ElKind::Chord(_)));
                }
                b.staves[st][mi].repeat_count = Some(pos);
                if pos == 1 {
                    b.push(
                        st,
                        0,
                        mi,
                        Frac::ZERO,
                        rank::CHORD,
                        ElKind::MeasureRepeat { n, dur: len },
                    );
                } else {
                    let id = b.chords.len();
                    let mut c = new_chord(st, 0, mi, Frac::ZERO);
                    c.rest = true;
                    c.dur_type = "measure";
                    c.duration = Some(len);
                    c.actual = len;
                    b.chords.push(c);
                    b.push(st, 0, mi, Frac::ZERO, rank::CHORD, ElKind::Chord(id));
                }
            }
        }
    }

    pair_slurs(b, &slur_events)?;
    let ties = pair_ties(b, &tie_starts, &tie_stops)?;
    pair_notes(b, &gliss, SpanInner::Gliss, Code::GlissandoUnpaired)?;
    pair_trills(b, &wavy)?;
    if !open_dir.is_empty() {
        return refuse(Code::SpanUnpaired);
    }
    // A pedal still down at the end lasts to the end (LilyPond prints no release).
    if let Some((i, _, _)) = pedal_open {
        let last = b.ms.len() - 1;
        b.vspans[i].end = Some((last, b.ms[last].len));
    }
    lyric_extenders(b, pl)?;
    ottava_pitches(b, first_chord, first_vspan, &ties)?;

    if pl.drum {
        let mut ds: Vec<DrumOut> = drums.into_values().collect();
        ds.sort_by_key(|d| d.pitch);
        instr.drums = Some(ds);
    }
    instr.clefs = header_clefs
        .iter()
        .enumerate()
        .filter_map(|(s, c)| match c {
            Some(t) if *t != "G" => Some((s + 1, *t)),
            _ => None,
        })
        .collect();
    b.parts.push(OutPart {
        track_name: p.name.clone(),
        instrument: instr,
        staves: staff_lines
            .iter()
            .zip(&rhythmic)
            .map(|(l, r)| StaffOut {
                drum: pl.drum,
                rhythmic: *r,
                lines: *l,
                brackets: Vec::new(),
                bar_line_span: false,
            })
            .collect(),
    });
    Ok(())
}

fn staff_transpose(
    list: &[(Option<usize>, mx::Transpose)],
    staves: usize,
) -> R<Option<mx::Transpose>> {
    let Some((_, first)) = list.first() else {
        return Ok(None);
    };
    for (s, t) in list {
        if t != first || s.is_some_and(|s| s == 0 || s > staves) {
            return refuse(Code::Transposition);
        }
    }
    Ok(Some(*first))
}

fn instrument_out(
    p: &mx::Part,
    pl: &Plan,
    current: Option<usize>,
    transpose: mx::Transpose,
) -> R<InstrOut> {
    let (dia, chrom) = totals(transpose);
    let ins = current.map(|i| &p.instruments[i]);
    let (template, program) = if pl.drum {
        // The one sound all score instruments name, if they name one.
        let mut sounds = p.instruments.iter().map(|i| i.sound.as_deref());
        let first = sounds.next().flatten();
        let sound = first.filter(|_| sounds.all(|s| s == first));
        let keys: Vec<Option<u8>> = p.instruments.iter().map(|i| i.unpitched).collect();
        (instruments::drum_template(sound, &keys), 0)
    } else {
        let t: Template = instruments::template(
            ins.and_then(|i| i.sound.as_deref()),
            ins.and_then(|i| i.name.as_deref()),
            ins.and_then(|i| i.program),
            chrom,
        )
        .ok_or_else(|| Refusal::new(Code::InstrumentUnmapped))?;
        (t, ins.and_then(|i| i.program).unwrap_or(0))
    };
    if program > 127 {
        return refuse(Code::Structure);
    }
    Ok(InstrOut {
        template,
        long_name: p.name.clone(),
        short_name: p.abbr.clone(),
        track_name: ins.and_then(|i| i.name.clone()).unwrap_or_default(),
        transpose: (dia, chrom),
        program,
        drums: None,
        clefs: Vec::new(),
    })
}

fn push_key(b: &mut Builder, pl: &Plan, s: usize, mi: usize, k: mx::Key, shift: i32) -> R<()> {
    let concert = k.fifths + shift;
    if concert.abs() > 7 {
        return refuse(Code::Key);
    }
    b.push(
        pl.base + s,
        0,
        mi,
        Frac::ZERO,
        rank::KEY,
        ElKind::KeySig {
            concert,
            actual: (shift != 0).then_some(k.fifths),
            mode: k.mode,
        },
    );
    Ok(())
}

fn new_chord(staff: usize, voice: usize, measure: usize, tick: Frac) -> ChordOut {
    ChordOut {
        staff,
        voice,
        measure,
        tick,
        grace: None,
        rest: false,
        rest_offset: None,
        dur_type: "quarter",
        dots: 0,
        duration: None,
        actual: Frac::ZERO,
        beam: None,
        stem: None,
        staff_move: 0,
        visible: true,
        notes: Vec::new(),
        artics: Vec::new(),
        ornaments: Vec::new(),
        arpeggio: None,
        tremolo: None,
        chordlines: Vec::new(),
        lyrics: Vec::new(),
        spans: Vec::new(),
        fermata: None,
        breath: None,
        tuplet: None,
        tuplet_end: false,
        graces: Vec::new(),
    }
}

fn new_note(pitch: i32, tpc: i32, tpc2: Option<i32>) -> NoteOut {
    NoteOut {
        pitch,
        tpc,
        tpc2,
        acc: None,
        head: None,
        head_type: None,
        parens: false,
        visible: true,
        fixed: false,
        fingerings: Vec::new(),
        let_ring: false,
        spans: Vec::new(),
    }
}

fn note_details(no: &mut NoteOut, n: &mx::Note) -> R<()> {
    no.visible = n.visible;
    no.let_ring = n.let_ring;
    no.fingerings = n.fingerings.clone();
    if let Some(h) = &n.head {
        let (head, ty) = notehead(h)?;
        no.head = head;
        no.head_type = ty;
        no.parens = h.parentheses;
    }
    Ok(())
}

fn beam_mode(n: &mx::Note, name: &str, rest: bool) -> Option<&'static str> {
    if !matches!(name, "eighth" | "16th" | "32nd" | "64th" | "128th") {
        return None;
    }
    let level = |k: u8| {
        n.beams
            .iter()
            .find(|(x, _)| *x == k)
            .map(|(_, v)| v.as_str())
    };
    match level(1) {
        None if rest => None,
        None => Some("no"),
        Some("begin") => Some("begin"),
        Some("continue" | "end") => {
            if level(2) == Some("begin") {
                Some("begin16")
            } else if level(3) == Some("begin") {
                Some("begin32")
            } else {
                Some("mid")
            }
        }
        Some(_) => Some("no"),
    }
}

fn tremolo_name(k: u32, two: bool) -> R<&'static str> {
    Ok(match (k, two) {
        (1, false) => "r8",
        (2, false) => "r16",
        (3, false) => "r32",
        (4, false) => "r64",
        (1, true) => "c8",
        (2, true) => "c16",
        (3, true) => "c32",
        (4, true) => "c64",
        _ => return refuse(Code::Tremolo),
    })
}

/// A written note for MuseScore's accidental rule: printed sign and its place.
struct AccNote {
    staff: usize,
    order: (Frac, u8, usize),
    chord: usize,
    note: usize,
    line: i32,
    step: u8,
    alter: i32,
    printed: Option<(String, bool, bool, bool)>,
}

/// MuseScore prints the accidentals its rule needs (per staff and measure, per line, from the
/// key); a printed sign the rule would leave out, a sign of another shape and every
/// cautionary sign are written as user accidentals.
fn accidentals(b: &mut Builder, notes: &mut [AccNote], key: mx::Key) -> R<()> {
    notes.sort_by_key(|n| (n.staff, n.order));
    let mut state: HashMap<(usize, i32), i32> = HashMap::new();
    for n in notes.iter() {
        let current = *state
            .get(&(n.staff, n.line))
            .unwrap_or(&key_alter(key.fifths, n.step));
        let needed = current != n.alter;
        state.insert((n.staff, n.line), n.alter);
        let Some((value, cautionary, parens, bracket)) = &n.printed else {
            continue;
        };
        let plain = match n.alter {
            0 => "natural",
            1 => "sharp",
            -1 => "flat",
            2 => "double-sharp",
            -2 => "flat-flat",
            _ => "",
        };
        let user = *cautionary || *parens || *bracket || !needed || value != plain;
        if user {
            b.chords[n.chord].notes[n.note].acc = Some(AccOut {
                subtype: accidental_subtype(value)?,
                bracket: if *parens {
                    Some(1)
                } else if *bracket {
                    Some(2)
                } else {
                    None
                },
            });
        }
    }
    Ok(())
}

/// Unnumbered rolls at one moment on several staves of a part are one arpeggio: the top
/// chord's sign spans the tracks down to the lowest chord's.
fn connect_arpeggios(b: &mut Builder, chords: &[usize]) {
    let mut by_tick: Vec<(Frac, Vec<usize>)> = Vec::new();
    for &c in chords {
        let ch = &b.chords[c];
        if ch.grace.is_some() || !matches!(ch.arpeggio, Some((_, Some(_)))) {
            continue;
        }
        match by_tick.iter_mut().find(|(t, _)| *t == ch.tick) {
            Some((_, v)) => v.push(c),
            None => by_tick.push((ch.tick, vec![c])),
        }
    }
    for (_, mut group) in by_tick {
        let track = |b: &Builder, c: usize| {
            let ch = &b.chords[c];
            (ch.staff as i64 + ch.staff_move as i64) * 4 + ch.voice as i64
        };
        group.sort_by_key(|c| track(b, *c));
        if group.len() < 2 {
            if let Some(c) = group.first() {
                let sub = b.chords[*c].arpeggio.map(|a| a.0).unwrap_or(0);
                b.chords[*c].arpeggio = Some((sub, None));
            }
            continue;
        }
        let top = group[0];
        let span = (track(b, *group.last().unwrap()) - track(b, top) + 1) as usize;
        let sub = b.chords[top].arpeggio.map(|a| a.0).unwrap_or(0);
        b.chords[top].arpeggio = Some((sub, Some(span)));
        for c in &group[1..] {
            b.chords[*c].arpeggio = None;
        }
    }
}

fn velocity(sound: Option<&mx::Sound>) -> Option<u32> {
    sound
        .and_then(|s| s.dynamics)
        .map(|d| (d * 0.9).round().clamp(1.0, 127.0) as u32)
}

fn metronome_sym(unit: &str, dots: u8) -> R<String> {
    let note = match unit {
        "whole" => "metNoteWhole",
        "half" => "metNoteHalfUp",
        "quarter" => "metNoteQuarterUp",
        "eighth" => "metNote8thUp",
        "16th" => "metNote16thUp",
        _ => return refuse(Code::Metronome),
    };
    let mut s = format!("<sym>{note}</sym>");
    for _ in 0..dots {
        s.push_str("<sym>space</sym><sym>metAugmentationDot</sym>");
    }
    Ok(s)
}

fn tempo_value(t: f64) -> f64 {
    (t / 60.0 * 1e6).round() / 1e6
}

/// The text of a dashed line and its placement; `own` when the words are in the line's own
/// direction (they are then not written again as a staff text).
struct LineText {
    text: String,
    below: bool,
    own: bool,
}

/// Directions, chord symbols, figured bass and measure-level sounds of one part's measure.
#[allow(clippy::too_many_arguments)]
fn directions(
    b: &mut Builder,
    pi: usize,
    p: &mx::Part,
    pl: &Plan,
    mi: usize,
    open: &mut HashMap<(u8, u32), usize>,
    pedal: &mut Option<(usize, bool, bool)>,
) -> R<()> {
    let m = &p.measures[mi];
    let len = b.ms[mi].len;
    let items = &m.items;
    // Words that name a dashed line: in the line's own direction (a text spanner's left
    // text, `<words>` then `<dashes>`), or in one written right before or after its start.
    let mut line_text: HashMap<usize, LineText> = HashMap::new();
    let mut consumed = vec![false; items.len()];
    for (i, it) in items.iter().enumerate() {
        let Kind::Dir(d) = &it.kind else { continue };
        if !d.types.iter().any(|t| {
            matches!(
                t,
                DirType::Dashes {
                    side: Side::Start,
                    ..
                }
            )
        }) {
            continue;
        }
        let own: Vec<&str> = d
            .types
            .iter()
            .filter_map(|t| match t {
                DirType::Words { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        if !own.is_empty()
            && d.sound.is_none()
            && d.types
                .iter()
                .all(|t| matches!(t, DirType::Words { .. } | DirType::Dashes { .. }))
        {
            line_text.insert(
                i,
                LineText {
                    text: own.join(" "),
                    below: d.below.unwrap_or(true),
                    own: true,
                },
            );
            continue;
        }
        for j in [i + 1, i.wrapping_sub(1)] {
            let Some(Kind::Dir(w)) = items.get(j).map(|x| &x.kind) else {
                continue;
            };
            if consumed[j] || items[j].tick != it.tick || w.staff != d.staff || w.sound.is_some() {
                continue;
            }
            if let [DirType::Words { text, .. }] = &w.types[..] {
                line_text.insert(
                    i,
                    LineText {
                        text: text.clone(),
                        below: w.below.unwrap_or(true),
                        own: false,
                    },
                );
                consumed[j] = true;
                break;
            }
        }
    }
    for (i, it) in items.iter().enumerate() {
        if consumed[i] {
            continue;
        }
        if it.tick > len {
            return refuse(Code::Structure);
        }
        match &it.kind {
            Kind::Dir(d) => {
                if d.staff > pl.staves {
                    return refuse(Code::Structure);
                }
                if b.text_fine == Some((mi, it.tick)) && is_fine_text(d) {
                    // The Fine marker (a system element, written from the first part).
                    if pi == 0 {
                        let fine = mx::Sound {
                            fine: true,
                            ..mx::Sound::default()
                        };
                        let text = match d.types.first() {
                            Some(DirType::Words { text, .. }) => Some(text.clone()),
                            _ => None,
                        };
                        jump_events(b, mi, it.tick, &fine, text, false, false);
                    }
                    continue;
                }
                direction(b, pi, pl, mi, it.tick, d, line_text.get(&i), open, pedal)?;
            }
            Kind::Harmony(h) => {
                if h.staff > pl.staves {
                    return refuse(Code::Structure);
                }
                let (mm, tt) = settle(&b.ms, mi, it.tick);
                let tpc = |(st, al): (u8, i32)| tpc_of(st, al);
                let mut name = match (&h.text, h.kind.as_str()) {
                    (Some(t), _) => t.clone(),
                    (None, "major") => String::new(),
                    _ => return refuse(Code::Harmony),
                };
                // Printed degrees follow the kind's text as MuseScore reads chord names. A
                // hidden omission is named too (LilyPond's `c:13` prints "13" without the
                // 11th; MuseScore's import names it "13no11" and plays no 11th); a hidden
                // added degree is one the kind's text already shows (the 7 of "7sus4").
                for (value, alter, kind, printed) in &h.degrees {
                    if !printed && (kind.as_str(), *alter) != ("subtract", 0) {
                        continue;
                    }
                    let sign = match alter {
                        0 => "",
                        1 => "#",
                        -1 => "b",
                        _ => return refuse(Code::Harmony),
                    };
                    match (kind.as_str(), *alter) {
                        ("add", 0) if name == "6" && *value == 9 => name.push('9'),
                        ("add", 0) => name.push_str(&format!("add{value}")),
                        ("add" | "alter", _) => name.push_str(&format!("{sign}{value}")),
                        ("subtract", 0) => name.push_str(&format!("no{value}")),
                        _ => return refuse(Code::Harmony),
                    }
                }
                let name = (!name.is_empty()).then_some(name);
                if h.root.is_none() && h.kind != "none" {
                    return refuse(Code::Harmony);
                }
                // "No chord" has a name and no root (MusicXML requires one; with it MuseScore
                // plays the root, its import writes none and stays silent).
                let none = h.kind == "none";
                if none && name.is_none() {
                    return refuse(Code::Harmony);
                }
                b.push(
                    pl.base + h.staff - 1,
                    0,
                    mm,
                    tt,
                    rank::TEXT,
                    ElKind::Harmony {
                        root: h.root.filter(|_| !none).map(tpc),
                        name,
                        bass: h.bass.filter(|_| !none).map(tpc),
                        visible: h.visible,
                    },
                );
            }
            Kind::Figures(fg) => {
                let staff = items[i..]
                    .iter()
                    .find_map(|x| match &x.kind {
                        Kind::Note(n) => Some(n.staff),
                        _ => None,
                    })
                    .unwrap_or(1);
                let modifier = |s: &Option<String>| -> R<Option<u8>> {
                    Ok(match s.as_deref() {
                        None => None,
                        Some("flat-flat" | "double-flat") => Some(1),
                        Some("flat") => Some(2),
                        Some("natural") => Some(3),
                        Some("sharp") => Some(4),
                        Some("double-sharp" | "sharp-sharp") => Some(5),
                        Some("slash") => Some(8),
                        Some(_) => return refuse(Code::FiguredBass),
                    })
                };
                let mut out = Vec::new();
                for fig in &fg.figures {
                    out.push(FigureOut {
                        prefix: modifier(&fig.prefix)?,
                        digit: fig.number.clone(),
                        suffix: modifier(&fig.suffix)?,
                    });
                }
                if fg.dur.is_zero() {
                    return refuse(Code::FiguredBass);
                }
                let (mm, tt) = settle(&b.ms, mi, it.tick);
                b.push(
                    pl.base + staff - 1,
                    0,
                    mm,
                    tt,
                    rank::TEXT,
                    ElKind::Figured {
                        ticks: fg.dur,
                        items: out,
                    },
                );
            }
            Kind::Sound(s) => {
                if s.sostenuto {
                    return refuse(Code::SostenutoPedal);
                }
                if let Some(t) = s.tempo {
                    tempo(b, mi, it.tick, t, String::new(), false, false)?;
                }
                if pi == 0 {
                    jump_events(b, mi, it.tick, s, None, false, false);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn tempo(
    b: &mut Builder,
    mi: usize,
    tick: Frac,
    bpm: f64,
    text: String,
    follow: bool,
    visible: bool,
) -> R<()> {
    let (mm, tt) = settle(&b.ms, mi, tick);
    // One tempo per moment (a system text): a shown mark replaces an unshown one there.
    for e in b.staves[0][mm].voices[0].iter_mut() {
        if let ElKind::Tempo {
            tempo: old_tempo,
            text: old_text,
            follow: old_follow,
            visible: old_visible,
        } = &mut e.kind
        {
            if e.tick != tt {
                continue;
            }
            if visible && !*old_visible {
                *old_tempo = tempo_value(bpm);
                *old_text = text;
                *old_follow = follow;
                *old_visible = true;
            }
            return Ok(());
        }
    }
    b.push(
        0,
        0,
        mm,
        tt,
        rank::TEXT,
        ElKind::Tempo {
            tempo: tempo_value(bpm),
            text,
            follow,
            visible,
        },
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn jump_events(
    b: &mut Builder,
    mi: usize,
    tick: Frac,
    s: &mx::Sound,
    text: Option<String>,
    segno_sign: bool,
    coda_sign: bool,
) -> bool {
    let mut any = false;
    let mut ev = |kind: JumpKind, id: String, text: Option<String>, sign: bool| {
        b.jumps.push(JumpEv {
            kind,
            id,
            m: mi,
            tick,
            text,
            sign,
        });
        any = true;
    };
    if let Some(id) = &s.segno {
        ev(JumpKind::Segno, id.clone(), None, segno_sign);
    }
    if let Some(id) = &s.coda {
        ev(JumpKind::Coda, id.clone(), None, coda_sign);
    }
    if let Some(id) = &s.tocoda {
        ev(JumpKind::ToCoda, id.clone(), text.clone(), coda_sign);
    }
    if s.fine {
        ev(JumpKind::Fine, String::new(), text.clone(), false);
    }
    if s.dacapo {
        ev(JumpKind::DaCapo, String::new(), text.clone(), false);
    }
    if let Some(id) = &s.dalsegno {
        ev(JumpKind::DalSegno, id.clone(), text, false);
    }
    any
}

#[allow(clippy::too_many_arguments)]
fn direction(
    b: &mut Builder,
    pi: usize,
    pl: &Plan,
    mi: usize,
    tick: Frac,
    d: &mx::Dir,
    line_text: Option<&LineText>,
    open: &mut HashMap<(u8, u32), usize>,
    pedal: &mut Option<(usize, bool, bool)>,
) -> R<()> {
    let staff = pl.base + d.staff - 1;
    let (mm, tt) = settle(&b.ms, mi, tick);
    let below = d.below.unwrap_or(false);
    let sound = d.sound.as_ref();
    if sound.is_some_and(|s| s.sostenuto) {
        return refuse(Code::SostenutoPedal);
    }
    let words: Vec<(&String, bool, bool)> = d
        .types
        .iter()
        .filter_map(|t| match t {
            DirType::Words { text, italic, bold } => Some((text, *italic, *bold)),
            _ => None,
        })
        .collect();
    let joined = (!words.is_empty()).then(|| {
        words
            .iter()
            .map(|(t, _, _)| t.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    });
    let has = |pred: fn(&DirType) -> bool| d.types.iter().any(pred);
    let segno_sign = has(|t| matches!(t, DirType::Segno));
    let coda_sign = has(|t| matches!(t, DirType::Coda));
    // A text spanner's own words are the line's begin text.
    let mut words_used = line_text.is_some_and(|l| l.own);
    let mut signs_used = false;
    if let Some(s) = sound {
        let jump = s.fine
            || s.dacapo
            || s.dalsegno.is_some()
            || s.tocoda.is_some()
            || s.segno.is_some()
            || s.coda.is_some();
        if pi > 0 && jump {
            // Markers and jumps are system elements, written once from the first part.
            words_used = true;
            signs_used = true;
        } else if jump_events(b, mi, tick, s, joined.clone(), segno_sign, coda_sign) {
            words_used = s.fine || s.dacapo || s.dalsegno.is_some() || s.tocoda.is_some();
            signs_used = true;
        }
    }
    // Tempo: the metronome mark with the words before it, or a tempo change alone.
    let metronome = d.types.iter().find_map(|t| match t {
        DirType::Metronome {
            unit,
            dots,
            per_minute,
            visible,
        } => Some((unit, *dots, per_minute, *visible)),
        _ => None,
    });
    let sound_tempo = sound.and_then(|s| s.tempo);
    if let Some((unit, dots, per_minute, visible)) = metronome {
        let bpm = match sound_tempo {
            Some(t) => t,
            None => {
                let pm: f64 = per_minute
                    .parse()
                    .map_err(|_| Refusal::new(Code::Metronome))?;
                let (_, len) = note_type(unit)?;
                let quarters = dotted(len, dots)?;
                pm * quarters.num() as f64 * 4.0 / quarters.den() as f64
            }
        };
        // A shown mark is the words and the metronome; a hidden one with words shows only
        // the words (LilyPond prints no number), a hidden one alone keeps its text unshown.
        let words_text = if words_used {
            None
        } else {
            joined.as_deref().map(escape)
        };
        words_used |= words_text.is_some();
        let mark = format!("{} = {}", metronome_sym(unit, dots)?, escape(per_minute));
        let (text, follow, shown) = match (words_text, visible) {
            (Some(w), true) => (format!("{w} {mark}"), true, true),
            (Some(w), false) => (w, false, true),
            (None, v) => (mark, true, v),
        };
        tempo(b, mi, tick, bpm, text, follow, shown)?;
    } else if let Some(t) = sound_tempo {
        let mut text = String::new();
        if !words_used {
            if let Some(w) = &joined {
                text = escape(w);
                words_used = true;
            }
        }
        let shown = !text.is_empty();
        tempo(b, mi, tick, t, text, false, shown)?;
    }
    for t in &d.types {
        match t {
            DirType::Words { text, italic, bold } => {
                if words_used {
                    continue;
                }
                if let Some(kind) = play_technique(text) {
                    b.push(
                        staff,
                        0,
                        mm,
                        tt,
                        rank::TEXT,
                        ElKind::PlayTech {
                            kind,
                            text: rich(text, *italic, *bold),
                            below,
                        },
                    );
                } else {
                    let expression = *italic && below && !*bold;
                    b.push(
                        staff,
                        0,
                        mm,
                        tt,
                        rank::TEXT,
                        ElKind::Text {
                            tag: if expression {
                                "Expression"
                            } else {
                                "StaffText"
                            },
                            text: if expression {
                                rich(text, true, false)
                            } else {
                                rich(text, *italic, *bold)
                            },
                            below: below && !expression,
                        },
                    );
                }
            }
            DirType::Rehearsal(text) => {
                if b.system_texts
                    .iter()
                    .any(|(m, t, k)| *m == mm && *t == tt && *k == *text)
                {
                    continue;
                }
                b.system_texts.push((mm, tt, text.clone()));
                b.push(
                    0,
                    0,
                    mm,
                    tt,
                    rank::TEXT,
                    ElKind::Text {
                        tag: "RehearsalMark",
                        text: escape(text),
                        below: false,
                    },
                );
            }
            DirType::Dynamics(names) => {
                for (k, name) in names.iter().enumerate() {
                    let (subtype, text) = if DYNAMICS.contains(&name.as_str()) {
                        (name.clone(), None)
                    } else {
                        ("other-dynamics".to_string(), Some(escape(name)))
                    };
                    b.push(
                        staff,
                        0,
                        mm,
                        tt,
                        rank::TEXT,
                        ElKind::Dynamic {
                            subtype,
                            text,
                            velocity: if k == 0 { velocity(sound) } else { None },
                            above: d.below == Some(false),
                        },
                    );
                }
            }
            DirType::Wedge {
                side,
                number,
                niente,
            } => {
                let key = (0, *number);
                match side {
                    Some(cresc) => {
                        if open.contains_key(&key) {
                            return refuse(Code::SpanUnpaired);
                        }
                        open.insert(key, b.vspans.len());
                        b.vspans.push(VSpan {
                            track: (staff, 0),
                            start: (mi, tick),
                            end: None,
                            inner: SpanInner::HairPin {
                                subtype: if *cresc { 0 } else { 1 },
                                niente: *niente,
                                above: d.below == Some(false),
                                text: None,
                            },
                        });
                    }
                    None => {
                        let i = open
                            .remove(&key)
                            .ok_or_else(|| Refusal::new(Code::SpanUnpaired))?;
                        // `niente` on the stop circles the tip of a diminuendo.
                        let stop_niente = *niente;
                        if let SpanInner::HairPin { niente, .. } = &mut b.vspans[i].inner {
                            *niente |= stop_niente;
                        }
                        b.vspans[i].end = Some((mi, tick));
                    }
                }
            }
            DirType::Dashes { side, number } => {
                let key = (1, *number);
                match side {
                    Side::Start => {
                        if open.contains_key(&key) {
                            return refuse(Code::SpanUnpaired);
                        }
                        let inner = match line_text {
                            Some(l) => match dynamic_line(&l.text) {
                                Some(subtype) => SpanInner::HairPin {
                                    subtype,
                                    niente: false,
                                    above: !l.below,
                                    text: Some(l.text.clone()),
                                },
                                None => SpanInner::TextLine {
                                    text: Some(l.text.clone()),
                                    below: l.below,
                                },
                            },
                            None => SpanInner::TextLine { text: None, below },
                        };
                        open.insert(key, b.vspans.len());
                        b.vspans.push(VSpan {
                            track: (staff, 0),
                            start: (mi, tick),
                            end: None,
                            inner,
                        });
                    }
                    Side::Stop => {
                        let i = open
                            .remove(&key)
                            .ok_or_else(|| Refusal::new(Code::SpanUnpaired))?;
                        b.vspans[i].end = Some((mi, tick));
                    }
                }
            }
            DirType::Pedal { kind, line, sign } => match kind.as_str() {
                "start" => {
                    if pedal.is_some() {
                        return refuse(Code::SpanUnpaired);
                    }
                    *pedal = Some((b.vspans.len(), *line, *sign));
                    b.vspans
                        .push(pedal_span(staff, mi, tick, *line, *sign, false));
                }
                "stop" | "change" => {
                    let (i, line, sign) = pedal
                        .take()
                        .ok_or_else(|| Refusal::new(Code::SpanUnpaired))?;
                    b.vspans[i].end = Some((mi, tick));
                    let change = kind == "change";
                    if let SpanInner::Pedal { end_hook, .. } = &mut b.vspans[i].inner {
                        if line {
                            *end_hook = Some(if change { 2 } else { 1 });
                        }
                    }
                    if change {
                        *pedal = Some((b.vspans.len(), line, sign));
                        b.vspans.push(pedal_span(staff, mi, tick, line, sign, true));
                    }
                }
                "sostenuto" => return refuse(Code::SostenutoPedal),
                _ => return refuse(Code::SpanUnpaired),
            },
            DirType::OctaveShift { kind, size, number } => {
                let key = (2, *number);
                match kind.as_str() {
                    "up" | "down" => {
                        let sub = match (kind.as_str(), size) {
                            ("down", 8) => "8va",
                            ("up", 8) => "8vb",
                            ("down", 15) => "15ma",
                            ("up", 15) => "15mb",
                            _ => return refuse(Code::OctaveShift),
                        };
                        if open.contains_key(&key) {
                            return refuse(Code::SpanUnpaired);
                        }
                        open.insert(key, b.vspans.len());
                        b.vspans.push(VSpan {
                            track: (staff, 0),
                            start: (mi, tick),
                            end: None,
                            inner: SpanInner::Ottava(sub),
                        });
                    }
                    "stop" => {
                        let i = open
                            .remove(&key)
                            .ok_or_else(|| Refusal::new(Code::SpanUnpaired))?;
                        b.vspans[i].end = Some((mi, tick));
                    }
                    _ => return refuse(Code::OctaveShift),
                }
            }
            DirType::Segno | DirType::Coda => {
                if signs_used {
                    continue;
                }
                let sym = if matches!(t, DirType::Segno) {
                    "segno"
                } else {
                    "coda"
                };
                b.push(
                    staff,
                    0,
                    mm,
                    tt,
                    rank::TEXT,
                    ElKind::Text {
                        tag: "StaffText",
                        text: format!("<sym>{sym}</sym>"),
                        below,
                    },
                );
            }
            DirType::Metronome { .. } => {}
        }
    }
    Ok(())
}

/// The HairPin subtype of a dashed dynamic line's text: 3 for a diminuendo line (`dim.`,
/// `decresc.`, which contains "cresc", so it is tested first), 2 for a crescendo line.
fn dynamic_line(text: &str) -> Option<u8> {
    let lower = text.to_lowercase();
    if lower.contains("dim") || lower.contains("decresc") {
        Some(3)
    } else if lower.contains("cresc") {
        Some(2)
    } else {
        None
    }
}

fn pedal_span(
    staff: usize,
    mi: usize,
    tick: Frac,
    line: bool,
    sign: bool,
    after_change: bool,
) -> VSpan {
    VSpan {
        track: (staff, 0),
        start: (mi, tick),
        end: None,
        inner: SpanInner::Pedal {
            line_visible: line,
            begin_hook: if !line {
                None
            } else if after_change {
                Some(2)
            } else if !sign {
                Some(1)
            } else {
                None
            },
            end_hook: None,
        },
    }
}

fn chord_pos(b: &Builder, c: usize) -> (usize, Frac) {
    (b.chords[c].measure, b.chords[c].tick)
}

/// The grace index of a chord for a location; after-graces cannot be located.
fn grace_index(b: &Builder, c: usize) -> R<Option<usize>> {
    match b.chords[c].grace {
        None => Ok(None),
        Some((_, i, false)) => Ok(Some(i)),
        Some((_, _, true)) => refuse(Code::SpannerGrace),
    }
}

fn track(b: &Builder, c: usize) -> (usize, usize) {
    (b.chords[c].staff, b.chords[c].voice)
}

/// Musical order of two chords: by time, a grace before its principal note.
fn order_key(b: &Builder, c: usize) -> R<(Frac, u8, usize)> {
    let ch = &b.chords[c];
    let (kind, i) = match ch.grace {
        None => (1, 0),
        Some((_, i, false)) => (0, i),
        Some((_, i, true)) => (2, i),
    };
    Ok((b.abs(c)?, kind, i))
}

fn chord_spanner(b: &mut Builder, from: At, to: At, inner: SpanInner, note_level: bool) -> R<()> {
    let ty = inner.type_name();
    let mut next = loc(chord_pos(b, from.chord), chord_pos(b, to.chord))?;
    next.grace = grace_index(b, to.chord)?;
    let from_grace = grace_index(b, from.chord)?;
    if note_level {
        next.notes = to.note as i64 - from.note as i64;
    }
    let prev = neg(next, from_grace);
    if note_level {
        b.chords[from.chord].notes[from.note]
            .spans
            .push(SpanEl::Start(inner, next));
        b.chords[to.chord].notes[to.note]
            .spans
            .push(SpanEl::End(ty, prev));
    } else {
        b.chords[from.chord].spans.push(SpanEl::Start(inner, next));
        b.chords[to.chord].spans.push(SpanEl::End(ty, prev));
    }
    Ok(())
}

/// Start/stop pairs by number in document order; a stop may come before its start in the
/// document but not in time (MusicXML's rule).
fn pairs(b: &Builder, events: &[(Side, u32, At)], code: Code) -> R<Vec<(At, At)>> {
    let mut out = Vec::new();
    let mut open: HashMap<u32, At> = HashMap::new();
    let mut early: HashMap<u32, Vec<At>> = HashMap::new();
    for (side, num, at) in events {
        match side {
            Side::Start => {
                if let Some(stops) = early.get_mut(num) {
                    if let Some(pos) = stops
                        .iter()
                        .position(|s| order_key(b, s.chord).ok() > order_key(b, at.chord).ok())
                    {
                        let stop = stops.remove(pos);
                        out.push((*at, stop));
                        continue;
                    }
                }
                if open.insert(*num, *at).is_some() {
                    return refuse(code);
                }
            }
            Side::Stop => match open.remove(num) {
                Some(start) => out.push((start, *at)),
                None => early.entry(*num).or_default().push(*at),
            },
        }
    }
    if !open.is_empty() || early.values().any(|v| !v.is_empty()) {
        return refuse(code);
    }
    Ok(out)
}

fn pair_slurs(b: &mut Builder, events: &[(Side, u32, At)]) -> R<()> {
    for (from, to) in pairs(b, events, Code::SlurUnpaired)? {
        if from.chord == to.chord {
            return refuse(Code::SlurUnpaired);
        }
        if b.chords[from.chord].rest || b.chords[to.chord].rest {
            return refuse(Code::RestMarks);
        }
        if track(b, from.chord) != track(b, to.chord) {
            return refuse(Code::SlurAcross);
        }
        let (from, to) = if order_key(b, from.chord)? <= order_key(b, to.chord)? {
            (from, to)
        } else {
            return refuse(Code::SlurUnpaired);
        };
        chord_spanner(b, from, to, SpanInner::Slur, false)?;
    }
    Ok(())
}

fn pair_notes(b: &mut Builder, events: &[(Side, u32, At)], inner: SpanInner, code: Code) -> R<()> {
    for (from, to) in pairs(b, events, code)? {
        if track(b, from.chord) != track(b, to.chord)
            || order_key(b, from.chord)? >= order_key(b, to.chord)?
        {
            return refuse(code);
        }
        chord_spanner(b, from, to, inner.clone(), true)?;
    }
    Ok(())
}

/// Each tie start to a stop of its pitch where the tied note ends, in its own voice if one is
/// there. The stops are looked up by (pitch, time), so tie-heavy scores pair in linear time.
fn pair_ties(b: &mut Builder, starts: &[(At, i32)], stops: &[(At, i32)]) -> R<Vec<(At, At)>> {
    let mut used = vec![false; stops.len()];
    let mut by_place: HashMap<(i32, Frac), Vec<usize>> = HashMap::new();
    for (i, (at, pitch)) in stops.iter().enumerate() {
        if let Ok(t) = b.abs(at.chord) {
            by_place.entry((*pitch, t)).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for (from, pitch) in starts {
        let end = b.abs(from.chord)?.add(b.chords[from.chord].actual)?;
        let candidates: Vec<usize> = by_place
            .get(&(*pitch, end))
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .copied()
            .filter(|i| !used[*i] && stops[*i].0.chord != from.chord)
            .collect();
        let pick = candidates
            .iter()
            .copied()
            .find(|i| track(b, stops[*i].0.chord) == track(b, from.chord))
            .or_else(|| candidates.first().copied());
        let Some(i) = pick else {
            return refuse(Code::TieUnpaired);
        };
        if track(b, stops[i].0.chord) != track(b, from.chord) {
            return refuse(Code::TieAcross);
        }
        used[i] = true;
        out.push((*from, stops[i].0));
        chord_spanner(b, *from, stops[i].0, SpanInner::Tie, true)?;
    }
    if used.iter().any(|u| !u) {
        return refuse(Code::TieUnpaired);
    }
    Ok(out)
}

/// Trill lines: from their first chord to where LilyPond ends them, on the first's track.
/// The exporter writes the stop on the note at that moment: `c''2\startTrillSpan d''2 |
/// e''1\stopTrillSpan` trills C and D, and LilyPond and `ariolos-midi` end the line where E
/// begins. A stop on the start chord itself (a `\stopTrillSpan` on a spacer during that note,
/// or a line left open on the last note) and one on an after-grace (`\afterGrace
/// c''1\startTrillSpan { b'16\stopTrillSpan c''16 }`) end the line with that note; one on a
/// grace before a note ends it where that note begins. A line left open from an earlier note
/// has a synthetic MusicXML stop on the final note. The XML cannot distinguish this
/// from an explicit stop there, so both MSCZ lines end at its onset. Native Ariolos
/// rendering and expressive MIDI retain the difference and cover that final note.
fn pair_trills(b: &mut Builder, events: &[(Side, u32, At, Option<bool>)]) -> R<()> {
    let positions: Vec<_> = events
        .iter()
        .map(|&(side, number, at, _)| (side, number, at))
        .collect();
    let placements: std::collections::HashMap<_, _> = events
        .iter()
        .filter(|(side, ..)| *side == Side::Start)
        .map(|&(_, _, at, side)| ((at.chord, at.note), side))
        .collect();
    for (from, to) in pairs(b, &positions, Code::SpanUnpaired)? {
        let (staff, voice) = track(b, from.chord);
        let start = chord_pos(b, from.chord);
        let principal = match b.chords[to.chord].grace {
            Some(_) => (0..b.chords.len())
                .find(|c| b.chords[*c].graces.contains(&to.chord))
                .ok_or_else(|| Refusal::new(Code::SpanUnpaired))?,
            None => to.chord,
        };
        let after_grace = matches!(b.chords[to.chord].grace, Some((_, _, true)));
        let to_c = &b.chords[principal];
        let onset = (to_c.measure, to_c.tick);
        let end =
            if principal == from.chord || after_grace || b.abs(principal)? <= b.abs(from.chord)? {
                (to_c.measure, to_c.tick.add(to_c.actual)?)
            } else {
                onset
            };
        b.vspans.push(VSpan {
            track: (staff, voice),
            start,
            end: Some(end),
            inner: SpanInner::Trill {
                placement: placements.get(&(from.chord, from.note)).copied().flatten(),
            },
        });
    }
    Ok(())
}

/// MuseScore keeps notes under an octave line an octave from where they sound (the line
/// plays the octave): the MusicXML's sounding pitches move by the line's shift. Lines are per
/// staff; a cross-staff chord or a tie across a line's end cannot be written.
fn ottava_pitches(
    b: &mut Builder,
    first_chord: usize,
    first_vspan: usize,
    ties: &[(At, At)],
) -> R<()> {
    let mut ranges: Vec<(usize, Frac, Frac, i32)> = Vec::new();
    for s in &b.vspans[first_vspan..] {
        let SpanInner::Ottava(sub) = s.inner else {
            continue;
        };
        let shift = match sub {
            "8va" => -12,
            "8vb" => 12,
            "15ma" => -24,
            _ => 24,
        };
        let end = s.end.ok_or_else(|| Refusal::new(Code::SpanUnpaired))?;
        ranges.push((
            s.track.0,
            b.ms[s.start.0].start.add(s.start.1)?,
            b.ms[end.0].start.add(end.1)?,
            shift,
        ));
    }
    if ranges.is_empty() {
        return Ok(());
    }
    let shift_at = |staff: usize, at: Frac| {
        ranges
            .iter()
            .find(|(s, a, z, _)| *s == staff && *a <= at && at < *z)
            .map_or(0, |r| r.3)
    };
    let mut shifts = vec![0; b.chords.len() - first_chord];
    for c in first_chord..b.chords.len() {
        let at = b.abs(c)?;
        let ch = &b.chords[c];
        let shift = shift_at(ch.staff, at);
        let display = (ch.staff as i64 + ch.staff_move as i64) as usize;
        if ch.staff_move != 0 && (shift != 0 || shift_at(display, at) != 0) {
            return refuse(Code::OctaveShift);
        }
        shifts[c - first_chord] = shift;
        for n in &mut b.chords[c].notes {
            n.pitch += shift;
            if !(0..=127).contains(&n.pitch) {
                return refuse(Code::PitchRange);
            }
        }
    }
    for (from, to) in ties {
        if shifts[from.chord - first_chord] != shifts[to.chord - first_chord] {
            return refuse(Code::OctaveShift);
        }
    }
    Ok(())
}

fn place_vspan(b: &mut Builder, s: VSpan) -> R<()> {
    let Some(end) = s.end else {
        return refuse(Code::SpanUnpaired);
    };
    let start = settle(&b.ms, s.start.0, s.start.1);
    let end = settle(&b.ms, end.0, end.1);
    if end < start || (end == start && !matches!(s.inner, SpanInner::Pedal { .. })) {
        return refuse(Code::SpanUnpaired);
    }
    let ty = s.inner.type_name();
    let next = loc(start, end)?;
    let prev = neg(next, None);
    let (staff, voice) = s.track;
    b.push(
        staff,
        voice,
        start.0,
        start.1,
        rank::SPAN_START,
        ElKind::Span(SpanEl::Start(s.inner, next)),
    );
    b.push(
        staff,
        voice,
        end.0,
        end.1,
        rank::SPAN_END,
        ElKind::Span(SpanEl::End(ty, prev)),
    );
    Ok(())
}

/// Melisma extenders: from the syllable's chord to the last chord of the melisma (before
/// the verse's next syllable or a rest), as MuseScore's `ticks_f`.
fn lyric_extenders(b: &mut Builder, pl: &Plan) -> R<()> {
    for s in pl.base..pl.base + pl.staves {
        for v in 0..4 {
            let mut ids: Vec<usize> = Vec::new();
            for m in &b.staves[s] {
                for e in &m.voices[v] {
                    if let ElKind::Chord(c) = e.kind {
                        ids.push(c);
                    }
                }
            }
            let mut keyed = Vec::with_capacity(ids.len());
            for c in ids {
                keyed.push((b.abs(c)?, c));
            }
            keyed.sort();
            for i in 0..keyed.len() {
                let c = keyed[i].1;
                for li in 0..b.chords[c].lyrics.len() {
                    if b.chords[c].lyrics[li].ticks.is_none() {
                        continue;
                    }
                    let verse = b.chords[c].lyrics[li].no;
                    let mut last = None;
                    for (t, k) in &keyed[i + 1..] {
                        let ch = &b.chords[*k];
                        if ch.rest || ch.lyrics.iter().any(|l| l.no == verse) {
                            break;
                        }
                        last = Some(*t);
                    }
                    let ticks = match last {
                        Some(t) => Some(t.sub(keyed[i].0)?),
                        None => None,
                    };
                    b.chords[c].lyrics[li].ticks = ticks;
                }
            }
        }
    }
    Ok(())
}

/// Brackets and braces with MuseScore's columns (0 next to the staves, outer groups further
/// left), and bar lines drawn through a part's staves and through groups that join them.
fn brackets(b: &mut Builder, plans: &[Plan]) {
    // (first staff, last staff, type or None, barline)
    let mut groups: Vec<(usize, usize, Option<u8>, bool)> = Vec::new();
    for pl in plans {
        if pl.staves > 1 {
            groups.push((pl.base, pl.base + pl.staves - 1, Some(1), true));
        }
    }
    for g in &b.doc.groups {
        let first = plans[g.first].base;
        let last = plans[g.last].base + plans[g.last].staves - 1;
        let ty = match g.symbol.as_deref() {
            Some("bracket") => Some(0),
            Some("brace") => Some(1),
            Some("square") => Some(2),
            Some("line") => Some(3),
            _ => None,
        };
        if groups
            .iter()
            .any(|x| x.0 == first && x.1 == last && x.2 == ty)
        {
            continue;
        }
        groups.push((first, last, ty, g.barline));
    }
    // Inner groups first; equal ranges keep the part's brace inside.
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by_key(|i| (groups[*i].1 - groups[*i].0, *i));
    let mut cols = vec![0usize; groups.len()];
    for (k, &i) in order.iter().enumerate() {
        let (f, l, ty, _) = groups[i];
        if ty.is_none() {
            continue;
        }
        let inner = order[..k]
            .iter()
            .filter(|j| {
                let (f2, l2, t2, _) = groups[**j];
                t2.is_some() && f2 >= f && l2 <= l
            })
            .map(|j| cols[*j] + 1)
            .max()
            .unwrap_or(0);
        cols[i] = inner;
    }
    let mut owner: Vec<(usize, usize)> = Vec::new();
    for (pi, pl) in plans.iter().enumerate() {
        for s in 0..pl.staves {
            owner.push((pi, s));
        }
    }
    for (i, (f, l, ty, barline)) in groups.iter().enumerate() {
        if let Some(t) = ty {
            let (pi, s) = owner[*f];
            b.parts[pi].staves[s]
                .brackets
                .push((*t, l - f + 1, cols[i]));
        }
        if *barline {
            for &(pi, s) in &owner[*f..*l] {
                b.parts[pi].staves[s].bar_line_span = true;
            }
        }
    }
}

/// MuseScore's play count of the repeat sign ending a volta. MuseScore counts how often it
/// reaches that sign and jumps back on all but the last time, so the count is the number of
/// the volta's passes that return, plus one: `\volta 1,3` and `\volta 2` of three passes
/// return once each (2 and 2; with the MusicXML's `times` 3 on both, MuseScore would play a
/// fourth pass). `times` is the repeat's number of passes, `endings` the volta's numbers
/// (`1,3`); `\volta 1,2` of three passes keeps 3.
fn volta_repeat_count(endings: &str, times: u32) -> u32 {
    let numbers: Vec<u32> = endings.split(',').filter_map(|e| e.parse().ok()).collect();
    let last = numbers.iter().copied().fold(times, u32::max);
    numbers.iter().filter(|n| **n < last).count() as u32 + 1
}

/// Repeats, voltas, bar line styles and system breaks from the first part.
fn structure(b: &mut Builder) -> R<()> {
    let p = &b.doc.parts[0];
    let nm = b.ms.len();
    let mut open_volta: Option<usize> = None;
    // A forward repeat not yet closed by a backward one: MuseScore cannot nest repeats.
    let mut open_repeat = false;
    let mut has_end_barline = vec![false; nm];
    for (mi, m) in p.measures.iter().enumerate() {
        for it in &m.items {
            match &it.kind {
                Kind::Barline(bl) => {
                    let mut end_repeat = false;
                    if let Some((forward, times)) = bl.repeat {
                        match (forward, bl.right) {
                            (true, false) => {
                                if open_repeat {
                                    return refuse(Code::Repeat);
                                }
                                open_repeat = true;
                                b.staves[0][mi].start_repeat = true;
                            }
                            (false, true) => {
                                open_repeat = false;
                                let count = match open_volta.map(|i| &b.vspans[i].inner) {
                                    Some(SpanInner::Volta { endings, .. }) => {
                                        volta_repeat_count(endings, times)
                                    }
                                    _ => times,
                                };
                                b.staves[0][mi].end_repeat = Some(count);
                                end_repeat = true;
                                has_end_barline[mi] = true;
                            }
                            _ => return refuse(Code::Repeat),
                        }
                    }
                    if let Some((number, kind, text)) = &bl.ending {
                        match (kind.as_str(), bl.right) {
                            ("start", false) => {
                                if open_volta.is_some() {
                                    return refuse(Code::Ending);
                                }
                                let endings: String =
                                    number.chars().filter(|c| !c.is_whitespace()).collect();
                                if endings.is_empty()
                                    || !endings.split(',').all(|e| e.parse::<u32>().is_ok())
                                {
                                    return refuse(Code::Ending);
                                }
                                let text = if text.is_empty() {
                                    format!("{number}.")
                                } else {
                                    text.clone()
                                };
                                open_volta = Some(b.vspans.len());
                                b.vspans.push(VSpan {
                                    track: (0, 0),
                                    start: (mi, Frac::ZERO),
                                    end: None,
                                    inner: SpanInner::Volta {
                                        text,
                                        endings,
                                        hook: false,
                                    },
                                });
                            }
                            ("stop" | "discontinue", true) => {
                                let i = open_volta
                                    .take()
                                    .ok_or_else(|| Refusal::new(Code::Ending))?;
                                b.vspans[i].end = Some((mi, b.ms[mi].len));
                                if let SpanInner::Volta { hook, .. } = &mut b.vspans[i].inner {
                                    *hook = kind == "stop";
                                }
                            }
                            _ => return refuse(Code::Ending),
                        }
                    }
                    let style = match (bl.style.as_deref(), bl.right) {
                        (None | Some("regular"), _) => None,
                        (Some("heavy-light"), false) if bl.repeat.is_some() => None,
                        (Some("light-heavy"), true) if end_repeat => None,
                        (Some("light-heavy"), true) => Some("end"),
                        (Some("light-light"), true) => Some("double"),
                        (Some("dashed"), true) => Some("dashed"),
                        (Some("dotted"), true) => Some("dotted"),
                        (Some("heavy"), true) => Some("heavy"),
                        (Some("heavy-heavy"), true) => Some("double-heavy"),
                        _ => return refuse(Code::Barline),
                    };
                    if let Some(st) = style {
                        has_end_barline[mi] = true;
                        let len = b.ms[mi].len;
                        for s in 0..b.staves.len() {
                            b.push(s, 0, mi, len, rank::BARLINE, ElKind::BarLine(Some(st)));
                        }
                    } else if bl.right && bl.style.is_some() {
                        has_end_barline[mi] = true;
                    }
                }
                Kind::Print {
                    new_system,
                    new_page,
                } if mi > 0 && (*new_system || *new_page) => {
                    b.staves[0][mi - 1].layout_break =
                        Some(if *new_page { "page" } else { "line" });
                }
                _ => {}
            }
        }
    }
    if open_volta.is_some() {
        return refuse(Code::Ending);
    }
    // LilyPond ends with a plain bar line where MuseScore would draw a final one.
    let last = nm - 1;
    if !has_end_barline[last] {
        let len = b.ms[last].len;
        for s in 0..b.staves.len() {
            b.push(s, 0, last, len, rank::BARLINE, ElKind::BarLine(None));
        }
    }
    Ok(())
}

/// Segno, coda, fine markers and D.C./D.S. jumps as MuseScore plays them (labels).
fn jumps(b: &mut Builder) -> R<()> {
    let evs = std::mem::take(&mut b.jumps);
    let mut segnos: Vec<String> = Vec::new();
    let mut codas: Vec<String> = Vec::new();
    for e in &evs {
        let list = match e.kind {
            JumpKind::Segno | JumpKind::DalSegno => &mut segnos,
            JumpKind::Coda | JumpKind::ToCoda => &mut codas,
            _ => continue,
        };
        if !list.contains(&e.id) {
            list.push(e.id.clone());
        }
    }
    let suffix = |i: usize| {
        if i == 0 {
            String::new()
        } else {
            (i + 1).to_string()
        }
    };
    let segno_label = |id: &str| {
        segnos
            .iter()
            .position(|x| x == id)
            .map(|i| format!("segno{}", suffix(i)))
    };
    let coda_labels = |id: &str| {
        codas
            .iter()
            .position(|x| x == id)
            .map(|i| (format!("coda{}", suffix(i)), format!("codab{}", suffix(i))))
    };
    let fines = evs.iter().filter(|e| e.kind == JumpKind::Fine).count();
    if fines > 1 {
        return refuse(Code::Jump);
    }
    let tocodas: Vec<&JumpEv> = evs.iter().filter(|e| e.kind == JumpKind::ToCoda).collect();
    let targets: Vec<&JumpEv> = evs.iter().filter(|e| e.kind == JumpKind::Coda).collect();
    for e in &evs {
        let start_measure = || -> R<usize> {
            if e.tick.is_zero() {
                Ok(e.m)
            } else if e.tick == b.ms[e.m].len && e.m + 1 < b.ms.len() {
                Ok(e.m + 1)
            } else {
                refuse(Code::Jump)
            }
        };
        let end_measure = || -> R<usize> {
            if e.tick == b.ms[e.m].len {
                Ok(e.m)
            } else if e.tick.is_zero() && e.m > 0 {
                Ok(e.m - 1)
            } else {
                refuse(Code::Jump)
            }
        };
        match e.kind {
            JumpKind::Segno => {
                let m = start_measure()?;
                b.staves[0][m].markers.push(MarkerOut {
                    right: false,
                    text: "<sym>segno</sym>".into(),
                    label: segno_label(&e.id).unwrap_or_default(),
                    kind: "segno",
                    visible: e.sign,
                });
            }
            JumpKind::Coda => {
                let m = start_measure()?;
                let (_, label) = coda_labels(&e.id).unwrap_or_default();
                b.staves[0][m].markers.push(MarkerOut {
                    right: false,
                    text: "<sym>coda</sym>".into(),
                    label,
                    kind: "codab",
                    visible: e.sign,
                });
            }
            JumpKind::ToCoda => {
                let m = end_measure()?;
                if !targets.iter().any(|t| t.id == e.id) {
                    return refuse(Code::Jump);
                }
                let (label, _) = coda_labels(&e.id).unwrap_or_default();
                let text = match (&e.text, e.sign) {
                    (_, true) => "<sym>coda</sym>".to_string(),
                    (Some(t), false) => escape(t),
                    (None, false) => "To Coda".to_string(),
                };
                b.staves[0][m].markers.push(MarkerOut {
                    right: true,
                    text,
                    label,
                    kind: "tocoda",
                    visible: true,
                });
            }
            JumpKind::Fine => {
                let m = end_measure()?;
                b.staves[0][m].markers.push(MarkerOut {
                    right: true,
                    text: escape(e.text.as_deref().unwrap_or("Fine")),
                    label: "fine".into(),
                    kind: "fine",
                    visible: true,
                });
            }
            JumpKind::DaCapo | JumpKind::DalSegno => {
                let m = end_measure()?;
                let jump_to = if e.kind == JumpKind::DaCapo {
                    "start".to_string()
                } else {
                    segno_label(&e.id).ok_or_else(|| Refusal::new(Code::Jump))?
                };
                if e.kind == JumpKind::DalSegno
                    && !evs
                        .iter()
                        .any(|x| x.kind == JumpKind::Segno && x.id == e.id)
                {
                    return refuse(Code::Jump);
                }
                // The MusicXML plays to a coda or Fine only where one is marked; the words
                // choose between both, a jump without either plays to the end.
                let words = e.text.as_deref().unwrap_or("").to_lowercase();
                let al_coda = !tocodas.is_empty() && (words.contains("coda") || fines == 0);
                let al_fine = !al_coda && fines == 1;
                let (until, cont) = if al_coda {
                    let [t] = tocodas[..] else {
                        return refuse(Code::Jump);
                    };
                    coda_labels(&t.id).ok_or_else(|| Refusal::new(Code::Jump))?
                } else if al_fine {
                    ("fine".to_string(), String::new())
                } else {
                    ("end".to_string(), String::new())
                };
                let default = if e.kind == JumpKind::DaCapo {
                    "D.C."
                } else {
                    "D.S."
                };
                b.staves[0][m].jumps.push(JumpOut {
                    text: escape(e.text.as_deref().unwrap_or(default)),
                    jump_to,
                    play_until: until,
                    continue_at: cont,
                });
            }
        }
    }
    Ok(())
}

/// Sorts a measure's voices, fills the gaps of voice 1 with invisible rests (or a measure
/// rest on a staff with no music) so MuseScore reads it complete.
fn finish_measure(b: &mut Builder, s: usize, m: usize) -> R<()> {
    let len = b.ms[m].len;
    for v in 0..4 {
        b.staves[s][m].voices[v].sort_by_key(|e| (e.tick, e.rank, e.seq));
    }
    let mut spans: Vec<(Frac, Frac)> = Vec::new();
    let mut annotations: Vec<Frac> = Vec::new();
    for e in &b.staves[s][m].voices[0] {
        match &e.kind {
            ElKind::Chord(c) => spans.push((e.tick, b.chords[*c].actual)),
            ElKind::MeasureRepeat { .. } => spans.push((Frac::ZERO, len)),
            ElKind::BarLine(_) => {}
            _ => annotations.push(e.tick),
        }
    }
    let others = (1..4).any(|v| {
        b.staves[s][m].voices[v]
            .iter()
            .any(|e| matches!(e.kind, ElKind::Chord(_)))
    });
    if spans.is_empty() {
        let id = b.chords.len();
        let mut c = new_chord(s, 0, m, Frac::ZERO);
        c.rest = true;
        c.dur_type = "measure";
        c.duration = Some(len);
        c.actual = len;
        c.visible = !others;
        b.chords.push(c);
        b.push(s, 0, m, Frac::ZERO, rank::CHORD, ElKind::Chord(id));
    } else {
        let mut gaps: Vec<(Frac, Frac)> = Vec::new();
        let mut cursor = Frac::ZERO;
        for (t, d) in &spans {
            if *t > cursor {
                gaps.push((cursor, *t));
            }
            cursor = cursor.max(t.add(*d)?);
        }
        if cursor < len {
            gaps.push((cursor, len));
        }
        for (a, z) in gaps {
            let mut cuts: Vec<Frac> = annotations
                .iter()
                .copied()
                .filter(|t| *t > a && *t < z)
                .collect();
            cuts.sort();
            cuts.dedup();
            let mut points = vec![a];
            points.extend(cuts);
            points.push(z);
            let mut pieces: Vec<(Frac, Vec<(&'static str, Frac)>)> = Vec::new();
            let mut ok = true;
            for w in points.windows(2) {
                match split_rests(w[1].sub(w[0])?) {
                    Ok(r) => pieces.push((w[0], r)),
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                pieces = vec![(a, split_rests(z.sub(a)?)?)];
            }
            for (start, rests) in pieces {
                let mut t = start;
                for (ty, l) in rests {
                    let id = b.chords.len();
                    let mut c = new_chord(s, 0, m, t);
                    c.rest = true;
                    c.visible = false;
                    c.dur_type = ty;
                    c.actual = l;
                    b.chords.push(c);
                    b.push(s, 0, m, t, rank::CHORD, ElKind::Chord(id));
                    t = t.add(l)?;
                }
            }
        }
    }
    b.staves[s][m].voices[0].sort_by_key(|e| (e.tick, e.rank, e.seq));
    Ok(())
}

/// The title frame and metaTags, as MuseScore imports the credits of a MusicXML file: the
/// title; centred subtitles as one subtitle text, line by line; composer and arranger on the
/// right; lyricist and the movement (a left subtitle, `\header piece`) in the poet text on
/// the left.
fn header(doc: &Doc, meta: &mut Vec<(&'static str, String)>) -> Vec<VText> {
    let mut title = Vec::new();
    let mut subtitle = Vec::new();
    let mut right = Vec::new();
    let mut left_top = Vec::new();
    let mut left_bottom = Vec::new();
    for c in &doc.credits {
        let left = c.justify.as_deref() == Some("left");
        let text = escape(&c.text).replace('\n', "<br/>");
        match c.kind.as_deref() {
            Some("title") => title.push(text),
            Some("subtitle") if left => left_bottom.push(text),
            Some("subtitle") => subtitle.push(text),
            Some("composer") | Some("arranger") => right.push(text),
            Some("lyricist") => left_top.push(text),
            _ => {}
        }
    }
    left_top.extend(left_bottom);
    let mut out = Vec::new();
    for (style, lines, size, left) in [
        ("title", title, None, false),
        ("subtitle", subtitle, Some("12"), false),
        ("composer", right, None, false),
        ("poet", left_top, Some("12"), true),
    ] {
        if !lines.is_empty() {
            out.push(VText {
                style,
                text: lines.join("<br/>"),
                size: size.map(str::to_string),
                left,
            });
        }
    }
    // Each title in its own slot, as MuseScore's import fills them: a lone movement title
    // stays the movement title (MuseScore exports it as `movement-title` again).
    if let Some(t) = &doc.work_title {
        meta.push(("workTitle", t.clone()));
    }
    if let Some(m) = &doc.movement_title {
        meta.push(("movementTitle", m.clone()));
    }
    if let Some(n) = &doc.work_number {
        meta.push(("workNumber", n.clone()));
    }
    for (kind, text) in &doc.creators {
        match kind.as_str() {
            "composer" => meta.push(("composer", text.clone())),
            "lyricist" => meta.push(("lyricist", text.clone())),
            "arranger" => meta.push(("arranger", text.clone())),
            _ => {}
        }
    }
    if let Some(r) = &doc.rights {
        meta.push(("copyright", r.clone()));
    }
    for (name, text) in &doc.misc {
        match name.as_str() {
            "dedication" => meta.push(("dedication", text.clone())),
            "meter" => meta.push(("meter", text.clone())),
            _ => {}
        }
    }
    out
}
