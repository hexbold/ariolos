//! Reads the Ariolos MusicXML export (`ariolos-musicxml`: MusicXML 4.0 partwise, a known
//! vocabulary) into positions and events. Every element is checked against the vocabulary
//! the writer handles; anything else refuses the score (`unknown_element:<parent>`).

use roxmltree::Node;

use crate::error::{refuse, refuse_at, Code, Refusal, R};
use crate::frac::Frac;

/// Largest accepted document.
pub const MAX_DOCUMENT_BYTES: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 64;
const MAX_MEASURES: usize = 20_000;
const MAX_PARTS: usize = 200;
const MAX_STAVES_PER_PART: usize = 8;

pub struct Doc {
    pub work_title: Option<String>,
    pub work_number: Option<String>,
    pub movement_title: Option<String>,
    pub creators: Vec<(String, String)>,
    pub rights: Option<String>,
    /// `<miscellaneous-field>`s: (name, text).
    pub misc: Vec<(String, String)>,
    pub credits: Vec<Credit>,
    pub parts: Vec<Part>,
    pub groups: Vec<Group>,
}

pub struct Credit {
    pub kind: Option<String>,
    pub text: String,
    pub justify: Option<String>,
}

pub struct Group {
    pub first: usize,
    pub last: usize,
    pub symbol: Option<String>,
    pub barline: bool,
}

pub struct Part {
    pub name: String,
    pub abbr: Option<String>,
    pub instruments: Vec<Instr>,
    pub measures: Vec<Measure>,
}

pub struct Instr {
    pub id: String,
    pub name: Option<String>,
    pub sound: Option<String>,
    pub program: Option<u8>,
    pub unpitched: Option<u8>,
}

pub struct Measure {
    pub implicit: bool,
    /// The furthest point the notes, forwards and backups reach.
    pub end: Frac,
    pub items: Vec<Item>,
}

pub struct Item {
    pub tick: Frac,
    pub kind: Kind,
}

pub enum Kind {
    Attr(Box<Attr>),
    Note(Box<Note>),
    Dir(Box<Dir>),
    Harmony(Box<Harmony>),
    Figures(Box<Figures>),
    Barline(Box<Barline>),
    Print { new_system: bool, new_page: bool },
    Sound(Box<Sound>),
}

#[derive(Default)]
pub struct Attr {
    pub divisions: Option<i64>,
    pub key: Option<Key>,
    pub time: Option<Time>,
    pub staves: Option<usize>,
    pub clefs: Vec<(usize, Clef)>,
    pub transpose: Vec<(Option<usize>, Transpose)>,
    pub multirest: Option<u32>,
    pub measure_repeat: Option<(bool, u32)>,
    pub staff_lines: Vec<(usize, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub fifths: i32,
    pub mode: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Time {
    pub beats: u32,
    pub beat_type: u32,
    /// 1 common, 2 cut (MuseScore's TimeSig subtype).
    pub symbol: u8,
    pub visible: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Clef {
    pub sign: String,
    pub line: Option<i32>,
    pub octave: i32,
    pub visible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Transpose {
    pub diatonic: i32,
    pub chromatic: i32,
    pub octave: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Start,
    Stop,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pitch {
    /// Step 0..6 = C..B.
    Note {
        step: u8,
        alter: i32,
        octave: i32,
    },
    Unpitched {
        step: u8,
        octave: i32,
    },
    Rest {
        measure: bool,
        display: Option<(u8, i32)>,
    },
}

pub struct Grace {
    pub slash: bool,
    pub after: bool,
}

pub struct Acc {
    pub value: String,
    pub cautionary: bool,
    pub parentheses: bool,
    pub bracket: bool,
}

pub struct Head {
    pub value: String,
    pub hollow: bool,
    pub parentheses: bool,
}

pub enum Arp {
    Roll { up: Option<bool>, numbered: bool },
    Bracket,
}

pub enum Trem {
    Single(u32),
    Start(u32),
    Stop,
}

pub struct Lyric {
    pub number: u32,
    /// The verse's name (`\\set stanza`), on every syllable while it is set.
    pub name: Option<String>,
    pub syllabic: Option<String>,
    pub text: String,
    pub extend: bool,
    pub above: bool,
}

pub struct Note {
    pub dur: Frac,
    pub chord: bool,
    pub grace: Option<Grace>,
    pub pitch: Pitch,
    pub staff: usize,
    pub voice: String,
    pub ntype: Option<String>,
    pub dots: u8,
    pub time_mod: Option<(u32, u32)>,
    pub tie_start: bool,
    pub tie_stop: bool,
    pub let_ring: bool,
    pub accidental: Option<Acc>,
    pub stem: Option<String>,
    pub head: Option<Head>,
    pub instrument: Option<String>,
    pub beams: Vec<(u8, String)>,
    pub visible: bool,
    pub slurs: Vec<(Side, u32)>,
    pub tuplets: Vec<Side>,
    pub gliss: Vec<(Side, u32)>,
    pub wavy: Vec<(Side, u32)>,
    /// MuseScore Articulation subtypes.
    pub artics: Vec<&'static str>,
    /// MuseScore Ornament subtypes.
    pub ornaments: Vec<&'static str>,
    /// MuseScore Breath symbols, written after the chord.
    pub breath: Option<&'static str>,
    /// MuseScore ChordLine subtypes.
    pub chordlines: Vec<u8>,
    pub fermata: Option<&'static str>,
    pub arpeggio: Option<Arp>,
    pub tremolo: Option<Trem>,
    pub fingerings: Vec<String>,
    pub lyrics: Vec<Lyric>,
    pub trill_mark: bool,
    /// Explicit trill placement: true below, false above.
    pub trill_placement: Option<bool>,
}

pub enum DirType {
    Words {
        text: String,
        italic: bool,
        bold: bool,
    },
    Rehearsal(String),
    Dynamics(Vec<String>),
    Wedge {
        side: Option<bool>,
        number: u32,
        niente: bool,
    },
    Dashes {
        side: Side,
        number: u32,
    },
    Pedal {
        kind: String,
        line: bool,
        sign: bool,
    },
    Metronome {
        unit: String,
        dots: u8,
        per_minute: String,
        visible: bool,
    },
    OctaveShift {
        kind: String,
        size: u32,
        number: u32,
    },
    Segno,
    Coda,
}

pub struct Dir {
    pub staff: usize,
    pub below: Option<bool>,
    pub types: Vec<DirType>,
    pub sound: Option<Sound>,
}

#[derive(Default)]
pub struct Sound {
    pub tempo: Option<f64>,
    pub dynamics: Option<f64>,
    pub dacapo: bool,
    pub dalsegno: Option<String>,
    pub segno: Option<String>,
    pub coda: Option<String>,
    pub tocoda: Option<String>,
    pub fine: bool,
    pub sostenuto: bool,
    pub midi_instrument: Option<String>,
}

pub struct Harmony {
    pub staff: usize,
    pub root: Option<(u8, i32)>,
    pub kind: String,
    pub text: Option<String>,
    pub bass: Option<(u8, i32)>,
    /// Degrees: (value, alter, type, printed).
    pub degrees: Vec<(u32, i32, String, bool)>,
    pub visible: bool,
}

pub struct Figure {
    pub prefix: Option<String>,
    pub number: Option<String>,
    pub suffix: Option<String>,
}

pub struct Figures {
    pub dur: Frac,
    pub figures: Vec<Figure>,
}

pub struct Barline {
    /// 0 left, 1 right.
    pub right: bool,
    pub style: Option<String>,
    pub repeat: Option<(bool, u32)>,
    pub ending: Option<(String, String, String)>,
}

fn unknown<T>(parent: &'static str) -> R<T> {
    refuse_at(Code::UnknownElement, parent)
}

fn structure<T>() -> R<T> {
    refuse(Code::Structure)
}

fn elements<'a, 'i>(n: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(|c| c.is_element())
}

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    elements(n).find(|c| c.tag_name().name() == tag)
}

fn text_of(n: Node) -> String {
    n.text().unwrap_or("").to_string()
}

fn child_text(n: Node, tag: &str) -> Option<String> {
    child(n, tag).map(|c| text_of(c).trim().to_string())
}

/// Every child element is one of `known`.
fn check(n: Node, known: &[&str], parent: &'static str) -> R<()> {
    for c in elements(n) {
        if !known.contains(&c.tag_name().name()) {
            return unknown(parent);
        }
    }
    Ok(())
}

fn int<T: std::str::FromStr>(s: &str) -> R<T> {
    s.trim()
        .parse::<T>()
        .map_err(|_| Refusal::new(Code::Structure))
}

fn int_child<T: std::str::FromStr>(n: Node, tag: &str) -> R<Option<T>> {
    child_text(n, tag).map(|s| int(&s)).transpose()
}

fn attr_yes(n: Node, a: &str) -> bool {
    n.attribute(a) == Some("yes")
}

fn number_attr(n: Node) -> R<u32> {
    n.attribute("number")
        .map(int)
        .transpose()
        .map(|v| v.unwrap_or(1))
}

fn step_of(s: &str) -> R<u8> {
    Ok(match s.trim() {
        "C" => 0,
        "D" => 1,
        "E" => 2,
        "F" => 3,
        "G" => 4,
        "A" => 5,
        "B" => 6,
        _ => return structure(),
    })
}

fn alter_of(n: Node, tag: &str) -> R<i32> {
    match child_text(n, tag) {
        None => Ok(0),
        Some(s) => {
            let v: f64 = s.parse().map_err(|_| Refusal::new(Code::Structure))?;
            if v.fract() != 0.0 {
                return refuse(Code::Microtone);
            }
            if v.abs() > 3.0 {
                return refuse(Code::PitchRange);
            }
            Ok(v as i32)
        }
    }
}

fn depth_ok(doc: &roxmltree::Document) -> bool {
    fn walk(n: Node, d: usize) -> bool {
        d <= MAX_DEPTH && elements(n).all(|c| walk(c, d + 1))
    }
    walk(doc.root_element(), 1)
}

pub fn parse(text: &str) -> R<Doc> {
    if text.len() > MAX_DOCUMENT_BYTES {
        return refuse(Code::Unreadable);
    }
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(text, options)
        .map_err(|_| Refusal::new(Code::Unreadable))?;
    if !depth_ok(&doc) {
        return refuse(Code::Unreadable);
    }
    let root = doc.root_element();
    if root.tag_name().name() != "score-partwise" {
        return refuse(Code::NotPartwise);
    }
    check(
        root,
        &[
            "work",
            "movement-number",
            "movement-title",
            "identification",
            "defaults",
            "credit",
            "part-list",
            "part",
        ],
        "score-partwise",
    )?;
    let mut d = Doc {
        work_title: None,
        work_number: None,
        movement_title: child_text(root, "movement-title"),
        creators: Vec::new(),
        rights: None,
        misc: Vec::new(),
        credits: Vec::new(),
        parts: Vec::new(),
        groups: Vec::new(),
    };
    if let Some(w) = child(root, "work") {
        check(w, &["work-number", "work-title"], "work")?;
        d.work_title = child_text(w, "work-title");
        d.work_number = child_text(w, "work-number");
    }
    if let Some(i) = child(root, "identification") {
        check(
            i,
            &["creator", "rights", "encoding", "source", "miscellaneous"],
            "identification",
        )?;
        for c in elements(i) {
            match c.tag_name().name() {
                "creator" => d.creators.push((
                    c.attribute("type").unwrap_or("").to_string(),
                    text_of(c).trim().to_string(),
                )),
                "rights" => d.rights = Some(text_of(c).trim().to_string()),
                "miscellaneous" => {
                    check(c, &["miscellaneous-field"], "miscellaneous")?;
                    for f in elements(c) {
                        d.misc.push((
                            f.attribute("name").unwrap_or("").to_string(),
                            text_of(f).trim().to_string(),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
    for c in elements(root).filter(|c| c.tag_name().name() == "credit") {
        check(c, &["credit-type", "credit-words"], "credit")?;
        if c.attribute("page").is_some_and(|p| p != "1") {
            continue;
        }
        let words: Vec<Node> = elements(c)
            .filter(|w| w.tag_name().name() == "credit-words")
            .collect();
        let [w] = words[..] else {
            return structure();
        };
        d.credits.push(Credit {
            kind: child_text(c, "credit-type"),
            text: text_of(w),
            justify: w.attribute("justify").map(str::to_string),
        });
    }
    let list = child(root, "part-list").ok_or_else(|| Refusal::new(Code::Structure))?;
    check(list, &["part-group", "score-part"], "part-list")?;
    let mut ids: Vec<String> = Vec::new();
    let mut open_groups: Vec<(u32, usize, Option<String>, bool)> = Vec::new();
    for c in elements(list) {
        match c.tag_name().name() {
            "score-part" => {
                let (id, part) = score_part(c)?;
                if ids.contains(&id) {
                    return structure();
                }
                ids.push(id);
                d.parts.push(part);
            }
            _ => {
                check(
                    c,
                    &[
                        "group-name",
                        "group-name-display",
                        "group-abbreviation",
                        "group-abbreviation-display",
                        "group-symbol",
                        "group-barline",
                        "group-time",
                    ],
                    "part-group",
                )?;
                let number = number_attr(c)?;
                match c.attribute("type") {
                    Some("start") => open_groups.push((
                        number,
                        d.parts.len(),
                        child_text(c, "group-symbol"),
                        child_text(c, "group-barline").as_deref() == Some("yes"),
                    )),
                    Some("stop") => {
                        let i = open_groups
                            .iter()
                            .rposition(|g| g.0 == number)
                            .ok_or_else(|| Refusal::new(Code::Structure))?;
                        let (_, first, symbol, barline) = open_groups.remove(i);
                        if first < d.parts.len() {
                            d.groups.push(Group {
                                first,
                                last: d.parts.len() - 1,
                                symbol,
                                barline,
                            });
                        }
                    }
                    _ => return structure(),
                }
            }
        }
    }
    if d.parts.is_empty() || d.parts.len() > MAX_PARTS || !open_groups.is_empty() {
        return structure();
    }
    let mut seen = vec![false; ids.len()];
    for p in elements(root).filter(|c| c.tag_name().name() == "part") {
        let id = p.attribute("id").unwrap_or("");
        let i = ids
            .iter()
            .position(|x| x == id)
            .ok_or_else(|| Refusal::new(Code::Structure))?;
        if seen[i] {
            return structure();
        }
        seen[i] = true;
        d.parts[i].measures = measures(p)?;
    }
    if seen.iter().any(|s| !s) {
        return structure();
    }
    Ok(d)
}

fn score_part(c: Node) -> R<(String, Part)> {
    check(
        c,
        &[
            "identification",
            "part-name",
            "part-name-display",
            "part-abbreviation",
            "part-abbreviation-display",
            "group",
            "score-instrument",
            "midi-device",
            "midi-instrument",
        ],
        "score-part",
    )?;
    let id = c.attribute("id").unwrap_or("").to_string();
    let mut instruments = Vec::new();
    for si in elements(c).filter(|e| e.tag_name().name() == "score-instrument") {
        check(
            si,
            &[
                "instrument-name",
                "instrument-abbreviation",
                "instrument-sound",
                "solo",
                "ensemble",
                "virtual-instrument",
            ],
            "score-instrument",
        )?;
        instruments.push(Instr {
            id: si.attribute("id").unwrap_or("").to_string(),
            name: child_text(si, "instrument-name"),
            sound: child_text(si, "instrument-sound"),
            program: None,
            unpitched: None,
        });
    }
    for mi in elements(c).filter(|e| e.tag_name().name() == "midi-instrument") {
        check(
            mi,
            &[
                "midi-channel",
                "midi-name",
                "midi-bank",
                "midi-program",
                "midi-unpitched",
                "volume",
                "pan",
                "elevation",
            ],
            "midi-instrument",
        )?;
        let id = mi.attribute("id").unwrap_or("");
        let Some(ins) = instruments.iter_mut().find(|i| i.id == id) else {
            return structure();
        };
        ins.program = int_child::<u8>(mi, "midi-program")?
            .map(|p| {
                p.checked_sub(1)
                    .ok_or_else(|| Refusal::new(Code::Structure))
            })
            .transpose()?;
        ins.unpitched = int_child::<u8>(mi, "midi-unpitched")?
            .map(|p| {
                p.checked_sub(1)
                    .ok_or_else(|| Refusal::new(Code::Structure))
            })
            .transpose()?;
    }
    Ok((
        id,
        Part {
            name: child_text(c, "part-name").unwrap_or_default(),
            abbr: child_text(c, "part-abbreviation"),
            instruments,
            measures: Vec::new(),
        },
    ))
}

fn measures(p: Node) -> R<Vec<Measure>> {
    check(p, &["measure"], "part")?;
    let mut out = Vec::new();
    let mut divisions: Option<i64> = None;
    for m in elements(p) {
        if out.len() >= MAX_MEASURES {
            return refuse(Code::Limit);
        }
        out.push(measure(m, &mut divisions)?);
    }
    if out.is_empty() {
        return structure();
    }
    Ok(out)
}

fn duration(n: Node, divisions: Option<i64>) -> R<Frac> {
    let d: i64 = int_child(n, "duration")?.ok_or_else(|| Refusal::new(Code::Structure))?;
    let div = divisions.ok_or_else(|| Refusal::new(Code::Structure))?;
    if d < 0 {
        return structure();
    }
    Frac::new(d, 4 * div)
}

fn offset(n: Node, divisions: Option<i64>) -> R<Frac> {
    match int_child::<i64>(n, "offset")? {
        None => Ok(Frac::ZERO),
        Some(o) => Frac::new(
            o,
            4 * divisions.ok_or_else(|| Refusal::new(Code::Structure))?,
        ),
    }
}

fn staff_of(n: Node) -> R<usize> {
    let s = int_child::<usize>(n, "staff")?.unwrap_or(1);
    if s == 0 || s > MAX_STAVES_PER_PART {
        return refuse(Code::Limit);
    }
    Ok(s)
}

fn measure(m: Node, divisions: &mut Option<i64>) -> R<Measure> {
    let mut items = Vec::new();
    let mut cursor = Frac::ZERO;
    let mut end = Frac::ZERO;
    // Figures before one note follow each other under it, each after the previous one's
    // duration (MusicXML: figures take their position from the next regular note, and their
    // durations place changes under a held note).
    let mut figures_at = Frac::ZERO;
    for c in elements(m) {
        let kind = match c.tag_name().name() {
            "attributes" => {
                let a = attributes(c)?;
                if let Some(d) = a.divisions {
                    *divisions = Some(d);
                }
                Kind::Attr(Box::new(a))
            }
            "note" => {
                let n = note(c, *divisions)?;
                if n.chord {
                    // A chord member starts with the note before it.
                    let prev = items.iter().rev().find_map(|i: &Item| match &i.kind {
                        Kind::Note(p) => Some((i.tick, p.dur)),
                        _ => None,
                    });
                    let Some((tick, dur)) = prev else {
                        return structure();
                    };
                    cursor = tick.add(dur)?;
                    items.push(Item {
                        tick,
                        kind: Kind::Note(Box::new(n)),
                    });
                    continue;
                }
                let tick = cursor;
                cursor = cursor.add(n.dur)?;
                end = end.max(cursor);
                if n.grace.is_none() {
                    figures_at = Frac::ZERO;
                }
                items.push(Item {
                    tick,
                    kind: Kind::Note(Box::new(n)),
                });
                continue;
            }
            "backup" | "forward" => {
                check(
                    c,
                    &["duration", "voice", "staff", "footnote", "level"],
                    "backup",
                )?;
                let d = duration(c, *divisions)?;
                cursor = if c.tag_name().name() == "backup" {
                    cursor.sub(d)?
                } else {
                    cursor.add(d)?
                };
                if cursor.is_negative() {
                    return structure();
                }
                end = end.max(cursor);
                figures_at = Frac::ZERO;
                continue;
            }
            "direction" => {
                let (d, off) = direction(c, *divisions)?;
                items.push(Item {
                    tick: cursor.add(off)?,
                    kind: Kind::Dir(Box::new(d)),
                });
                continue;
            }
            "harmony" => {
                let (h, off) = harmony(c, *divisions)?;
                items.push(Item {
                    tick: cursor.add(off)?,
                    kind: Kind::Harmony(Box::new(h)),
                });
                continue;
            }
            "figured-bass" => {
                check(c, &["figure", "duration"], "figured-bass")?;
                let mut figures = Vec::new();
                for f in elements(c).filter(|f| f.tag_name().name() == "figure") {
                    check(
                        f,
                        &["prefix", "figure-number", "suffix", "extend"],
                        "figure",
                    )?;
                    if child(f, "extend").is_some() {
                        return refuse(Code::FiguredBass);
                    }
                    figures.push(Figure {
                        prefix: child_text(f, "prefix"),
                        number: child_text(f, "figure-number"),
                        suffix: child_text(f, "suffix"),
                    });
                }
                let dur = if child(c, "duration").is_some() {
                    duration(c, *divisions)?
                } else {
                    Frac::ZERO
                };
                let tick = cursor.add(figures_at)?;
                figures_at = figures_at.add(dur)?;
                items.push(Item {
                    tick,
                    kind: Kind::Figures(Box::new(Figures { dur, figures })),
                });
                continue;
            }
            "barline" => Kind::Barline(Box::new(barline(c)?)),
            "print" => {
                check(
                    c,
                    &[
                        "system-layout",
                        "page-layout",
                        "staff-layout",
                        "measure-numbering",
                    ],
                    "print",
                )?;
                Kind::Print {
                    new_system: attr_yes(c, "new-system"),
                    new_page: attr_yes(c, "new-page"),
                }
            }
            "sound" => Kind::Sound(Box::new(sound(c)?)),
            _ => return unknown("measure"),
        };
        items.push(Item { tick: cursor, kind });
    }
    Ok(Measure {
        implicit: attr_yes(m, "implicit"),
        end,
        items,
    })
}

fn attributes(c: Node) -> R<Attr> {
    check(
        c,
        &[
            "divisions",
            "key",
            "time",
            "staves",
            "clef",
            "transpose",
            "measure-style",
            "staff-details",
        ],
        "attributes",
    )?;
    let mut a = Attr {
        divisions: int_child(c, "divisions")?,
        staves: int_child(c, "staves")?,
        ..Attr::default()
    };
    if a.divisions.is_some_and(|d| d <= 0 || d > 1_000_000) {
        return structure();
    }
    if a.staves.is_some_and(|s| s == 0 || s > MAX_STAVES_PER_PART) {
        return refuse(Code::Limit);
    }
    for e in elements(c) {
        match e.tag_name().name() {
            "key" => {
                check(e, &["cancel", "fifths", "mode"], "key")?;
                if e.attribute("number").is_some() {
                    return refuse(Code::Key);
                }
                let fifths: i32 = int_child(e, "fifths")?.ok_or_else(|| Refusal::new(Code::Key))?;
                if fifths.abs() > 7 {
                    return refuse(Code::Key);
                }
                let mode = match child_text(e, "mode").as_deref() {
                    None => None,
                    Some("major") => Some("major"),
                    Some("minor") => Some("minor"),
                    Some("ionian") => Some("ionian"),
                    Some("dorian") => Some("dorian"),
                    Some("phrygian") => Some("phrygian"),
                    Some("lydian") => Some("lydian"),
                    Some("mixolydian") => Some("mixolydian"),
                    Some("aeolian") => Some("aeolian"),
                    Some("locrian") => Some("locrian"),
                    Some("none") => None,
                    Some(_) => return refuse(Code::Key),
                };
                a.key = Some(Key { fifths, mode });
            }
            "time" => {
                check(e, &["beats", "beat-type"], "time")?;
                if e.attribute("number").is_some() {
                    return refuse(Code::Time);
                }
                let beats: Vec<Node> = elements(e)
                    .filter(|b| b.tag_name().name() == "beats")
                    .collect();
                let types: Vec<Node> = elements(e)
                    .filter(|b| b.tag_name().name() == "beat-type")
                    .collect();
                let ([b], [t]) = (&beats[..], &types[..]) else {
                    return refuse(Code::Time);
                };
                let beats: u32 = int(&text_of(*b)).map_err(|_| Refusal::new(Code::Time))?;
                let beat_type: u32 = int(&text_of(*t)).map_err(|_| Refusal::new(Code::Time))?;
                if beats == 0 || beats > 128 || !beat_type.is_power_of_two() || beat_type > 128 {
                    return refuse(Code::Time);
                }
                let symbol = match e.attribute("symbol") {
                    None | Some("normal") => 0,
                    Some("common") if beats == 4 && beat_type == 4 => 1,
                    Some("cut") if beats == 2 && beat_type == 2 => 2,
                    Some(_) => return refuse(Code::Time),
                };
                a.time = Some(Time {
                    beats,
                    beat_type,
                    symbol,
                    visible: e.attribute("print-object") != Some("no"),
                });
            }
            "clef" => {
                check(e, &["sign", "line", "clef-octave-change"], "clef")?;
                let staff = e.attribute("number").map(int).transpose()?.unwrap_or(1);
                a.clefs.push((
                    staff,
                    Clef {
                        sign: child_text(e, "sign").unwrap_or_default(),
                        line: int_child(e, "line")?,
                        octave: int_child(e, "clef-octave-change")?.unwrap_or(0),
                        visible: e.attribute("print-object") != Some("no"),
                    },
                ));
            }
            "transpose" => {
                check(
                    e,
                    &["diatonic", "chromatic", "octave-change", "double"],
                    "transpose",
                )?;
                if child(e, "double").is_some() {
                    return refuse(Code::Transposition);
                }
                let staff = e.attribute("number").map(int).transpose()?;
                a.transpose.push((
                    staff,
                    Transpose {
                        diatonic: int_child(e, "diatonic")?.unwrap_or(0),
                        chromatic: int_child(e, "chromatic")?.unwrap_or(0),
                        octave: int_child(e, "octave-change")?.unwrap_or(0),
                    },
                ));
            }
            "measure-style" => {
                check(
                    e,
                    &["multiple-rest", "measure-repeat", "beat-repeat", "slash"],
                    "measure-style",
                )?;
                for s in elements(e) {
                    match s.tag_name().name() {
                        "multiple-rest" => a.multirest = Some(int(&text_of(s))?),
                        "measure-repeat" => {
                            let start = s.attribute("type") == Some("start");
                            let n = if start { int(&text_of(s))? } else { 0 };
                            a.measure_repeat = Some((start, n));
                        }
                        _ => return refuse(Code::Repeat),
                    }
                }
            }
            "staff-details" => {
                check(e, &["staff-lines"], "staff-details")?;
                let staff = e.attribute("number").map(int).transpose()?.unwrap_or(1);
                if let Some(l) = int_child::<u32>(e, "staff-lines")? {
                    a.staff_lines.push((staff, l));
                }
            }
            _ => {}
        }
    }
    Ok(a)
}

fn note(c: Node, divisions: Option<i64>) -> R<Note> {
    check(
        c,
        &[
            "grace",
            "cue",
            "chord",
            "pitch",
            "unpitched",
            "rest",
            "duration",
            "tie",
            "instrument",
            "voice",
            "type",
            "dot",
            "accidental",
            "time-modification",
            "stem",
            "notehead",
            "staff",
            "beam",
            "notations",
            "lyric",
        ],
        "note",
    )?;
    if child(c, "cue").is_some() {
        return unknown("note");
    }
    let grace = child(c, "grace").map(|g| Grace {
        slash: attr_yes(g, "slash"),
        after: g.attribute("steal-time-previous").is_some(),
    });
    let pitch = if let Some(p) = child(c, "pitch") {
        check(p, &["step", "alter", "octave"], "pitch")?;
        Pitch::Note {
            step: step_of(&child_text(p, "step").unwrap_or_default())?,
            alter: alter_of(p, "alter")?,
            octave: int_child(p, "octave")?.ok_or_else(|| Refusal::new(Code::Structure))?,
        }
    } else if let Some(u) = child(c, "unpitched") {
        check(u, &["display-step", "display-octave"], "unpitched")?;
        Pitch::Unpitched {
            step: step_of(&child_text(u, "display-step").unwrap_or_default())?,
            octave: int_child(u, "display-octave")?.ok_or_else(|| Refusal::new(Code::Structure))?,
        }
    } else if let Some(r) = child(c, "rest") {
        check(r, &["display-step", "display-octave"], "rest")?;
        let display = match child_text(r, "display-step") {
            Some(s) => Some((
                step_of(&s)?,
                int_child(r, "display-octave")?.ok_or_else(|| Refusal::new(Code::Structure))?,
            )),
            None => None,
        };
        Pitch::Rest {
            measure: attr_yes(r, "measure"),
            display,
        }
    } else {
        return structure();
    };
    let dur = if grace.is_some() {
        Frac::ZERO
    } else {
        duration(c, divisions)?
    };
    let mut n = Note {
        dur,
        chord: child(c, "chord").is_some(),
        grace,
        pitch,
        staff: staff_of(c)?,
        voice: child_text(c, "voice").unwrap_or_else(|| "1".to_string()),
        ntype: child_text(c, "type"),
        dots: elements(c).filter(|e| e.tag_name().name() == "dot").count() as u8,
        time_mod: None,
        tie_start: false,
        tie_stop: false,
        let_ring: false,
        accidental: None,
        stem: child_text(c, "stem"),
        head: None,
        instrument: child(c, "instrument").and_then(|i| i.attribute("id").map(str::to_string)),
        beams: Vec::new(),
        visible: c.attribute("print-object") != Some("no"),
        slurs: Vec::new(),
        tuplets: Vec::new(),
        gliss: Vec::new(),
        wavy: Vec::new(),
        artics: Vec::new(),
        ornaments: Vec::new(),
        breath: None,
        chordlines: Vec::new(),
        fermata: None,
        arpeggio: None,
        tremolo: None,
        fingerings: Vec::new(),
        lyrics: Vec::new(),
        trill_mark: false,
        trill_placement: None,
    };
    for e in elements(c) {
        match e.tag_name().name() {
            "tie" => match e.attribute("type") {
                Some("start") => n.tie_start = true,
                Some("stop") => n.tie_stop = true,
                _ => return structure(),
            },
            "time-modification" => {
                check(e, &["actual-notes", "normal-notes"], "time-modification")?;
                let a: u32 =
                    int_child(e, "actual-notes")?.ok_or_else(|| Refusal::new(Code::Structure))?;
                let b: u32 =
                    int_child(e, "normal-notes")?.ok_or_else(|| Refusal::new(Code::Structure))?;
                if a == 0 || b == 0 || a > 1000 || b > 1000 {
                    return refuse(Code::Limit);
                }
                n.time_mod = Some((a, b));
            }
            "accidental" => {
                n.accidental = Some(Acc {
                    value: text_of(e).trim().to_string(),
                    cautionary: attr_yes(e, "cautionary"),
                    parentheses: attr_yes(e, "parentheses"),
                    bracket: attr_yes(e, "bracket"),
                })
            }
            "notehead" => {
                n.head = Some(Head {
                    value: text_of(e).trim().to_string(),
                    hollow: e.attribute("filled") == Some("no"),
                    parentheses: attr_yes(e, "parentheses"),
                })
            }
            "beam" => {
                let num: u8 = number_attr(e)?
                    .try_into()
                    .map_err(|_| Refusal::new(Code::Structure))?;
                n.beams.push((num, text_of(e).trim().to_string()));
            }
            "notations" => notations(e, &mut n)?,
            "lyric" => n.lyrics.push(lyric(e)?),
            _ => {}
        }
    }
    Ok(n)
}

fn side(n: Node) -> R<Side> {
    match n.attribute("type") {
        Some("start") => Ok(Side::Start),
        Some("stop") => Ok(Side::Stop),
        _ => structure(),
    }
}

fn notations(c: Node, n: &mut Note) -> R<()> {
    check(
        c,
        &[
            "tied",
            "slur",
            "tuplet",
            "glissando",
            "ornaments",
            "technical",
            "articulations",
            "fermata",
            "arpeggiate",
            "non-arpeggiate",
        ],
        "notations",
    )?;
    for e in elements(c) {
        match e.tag_name().name() {
            "tied" => {
                if e.attribute("type") == Some("let-ring") {
                    n.let_ring = true;
                }
            }
            "slur" => {
                if e.attribute("type") == Some("continue") {
                    return refuse(Code::SlurUnpaired);
                }
                n.slurs.push((side(e)?, number_attr(e)?));
            }
            "tuplet" => {
                check(e, &["tuplet-actual", "tuplet-normal"], "tuplet")?;
                n.tuplets.push(side(e)?);
            }
            "glissando" => n.gliss.push((side(e)?, number_attr(e)?)),
            "ornaments" => ornaments(e, n)?,
            "technical" => technical(e, n)?,
            "articulations" => articulations(e, n)?,
            "fermata" => {
                let inverted = e.attribute("type") == Some("inverted");
                n.fermata = Some(match (text_of(e).trim(), inverted) {
                    ("" | "normal", false) => "fermataAbove",
                    ("" | "normal", true) => "fermataBelow",
                    ("angled", false) => "fermataShortAbove",
                    ("angled", true) => "fermataShortBelow",
                    ("square", false) => "fermataLongAbove",
                    ("square", true) => "fermataLongBelow",
                    _ => return unknown("fermata"),
                });
            }
            "arpeggiate" => {
                n.arpeggio = Some(Arp::Roll {
                    up: match e.attribute("direction") {
                        None => None,
                        Some("up") => Some(true),
                        Some("down") => Some(false),
                        Some(_) => return structure(),
                    },
                    numbered: e.attribute("number").is_some(),
                })
            }
            _ => n.arpeggio = Some(Arp::Bracket),
        }
    }
    Ok(())
}

fn trill_placement(e: Node) -> R<Option<bool>> {
    match e.attribute("placement") {
        Some("below") => Ok(Some(true)),
        Some("above") => Ok(Some(false)),
        None => Ok(None),
        Some(_) => structure(),
    }
}

fn ornaments(c: Node, n: &mut Note) -> R<()> {
    for e in elements(c) {
        let long = attr_yes(e, "long");
        let approach = e.attribute("approach");
        let departure = e.attribute("departure");
        let sym = match e.tag_name().name() {
            "trill-mark" => {
                n.trill_mark = true;
                if n.trill_placement.is_none() {
                    n.trill_placement = trill_placement(e)?;
                }
                continue;
            }
            "wavy-line" => {
                let sd = side(e)?;
                n.wavy.push((sd, number_attr(e)?));
                if sd == Side::Start {
                    n.trill_placement = trill_placement(e)?.or(n.trill_placement);
                }
                continue;
            }
            "accidental-mark" => return refuse(Code::TrillAccidental),
            "tremolo" => {
                let marks: u32 = int(&text_of(e)).unwrap_or(3);
                n.tremolo = Some(match e.attribute("type") {
                    Some("single") | None => Trem::Single(marks),
                    Some("start") => Trem::Start(marks),
                    Some("stop") => Trem::Stop,
                    Some(_) => return refuse(Code::Tremolo),
                });
                continue;
            }
            "turn" | "delayed-turn" => "ornamentTurn",
            "inverted-turn" => "ornamentTurnInverted",
            "mordent" => match (long, approach, departure) {
                (false, None, None) => "ornamentMordent",
                (true, None, None) => "ornamentPrallMordent",
                (true, Some("below"), None) => "ornamentUpMordent",
                (true, Some("above"), None) => "ornamentDownMordent",
                _ => return unknown("ornaments"),
            },
            "inverted-mordent" => match (long, approach, departure) {
                (false, None, None) => "ornamentShortTrill",
                (true, None, None) => "ornamentTremblement",
                (true, Some("below"), None) => "ornamentUpPrall",
                (true, Some("above"), None) => "ornamentPrecompMordentUpperPrefix",
                (true, None, Some("above")) => "ornamentPrallUp",
                (true, None, Some("below")) => "ornamentPrallDown",
                _ => return unknown("ornaments"),
            },
            _ => return unknown("ornaments"),
        };
        n.ornaments.push(sym);
    }
    Ok(())
}

fn technical(c: Node, n: &mut Note) -> R<()> {
    for e in elements(c) {
        let sym = match e.tag_name().name() {
            "up-bow" => "stringsUpBow",
            "down-bow" => "stringsDownBow",
            "harmonic" => {
                check(e, &["natural"], "harmonic")?;
                "stringsHarmonic"
            }
            "open-string" => "brassMuteOpen",
            "stopped" => "brassMuteClosed",
            "snap-pizzicato" => "pluckedSnapPizzicatoAbove",
            "fingering" => {
                n.fingerings.push(text_of(e).trim().to_string());
                continue;
            }
            _ => return unknown("technical"),
        };
        n.artics.push(sym);
    }
    Ok(())
}

fn articulations(c: Node, n: &mut Note) -> R<()> {
    for e in elements(c) {
        let sym = match e.tag_name().name() {
            "accent" => "articAccentAbove",
            "strong-accent" => "articMarcatoAbove",
            "staccato" => "articStaccatoAbove",
            "tenuto" => "articTenutoAbove",
            "staccatissimo" => "articStaccatissimoAbove",
            "detached-legato" => "articTenutoStaccatoAbove",
            "soft-accent" => "articSoftAccentAbove",
            "breath-mark" => {
                n.breath = Some("breathMarkComma");
                continue;
            }
            "caesura" => {
                n.breath = Some("caesura");
                continue;
            }
            "falloff" => {
                n.chordlines.push(1);
                continue;
            }
            "doit" => {
                n.chordlines.push(2);
                continue;
            }
            _ => return unknown("articulations"),
        };
        n.artics.push(sym);
    }
    Ok(())
}

fn lyric(c: Node) -> R<Lyric> {
    check(c, &["syllabic", "text", "elision", "extend"], "lyric")?;
    let mut text = String::new();
    let mut first_syllabic = None;
    let mut last_syllabic = None;
    let mut elided = false;
    let mut has_text = false;
    let mut has_ink = false;
    for part in elements(c) {
        match part.tag_name().name() {
            "text" => {
                if elements(part).next().is_some() {
                    return refuse(Code::Lyric);
                }
                let run = text_of(part);
                has_text = true;
                has_ink |= !run.trim().is_empty();
                text.push_str(&run);
            }
            "syllabic" => {
                let s = text_of(part).trim().to_string();
                if has_text
                    || last_syllabic.is_some()
                    || !matches!(s.as_str(), "single" | "begin" | "middle" | "end")
                {
                    return refuse(Code::Lyric);
                }
                if !elided {
                    first_syllabic = Some(s.clone());
                }
                last_syllabic = Some(s);
            }
            "elision" => {
                if !has_ink || elements(part).next().is_some() {
                    return refuse(Code::Lyric);
                }
                let sign = text_of(part);
                if sign.is_empty() {
                    if !matches!(
                        part.attribute("smufl"),
                        None | Some("lyricsElision" | "lyricsElisionNarrow" | "lyricsElisionWide")
                    ) {
                        return refuse(Code::Lyric);
                    }
                    text.push('\u{203f}');
                } else {
                    text.push_str(&sign);
                }
                elided = true;
                has_text = false;
                has_ink = false;
                last_syllabic = None;
            }
            _ => {}
        }
    }
    if !has_text || (elided && !has_ink) {
        return refuse(Code::Lyric);
    }
    let syllabic = if elided {
        let before = matches!(first_syllabic.as_deref(), Some("end" | "middle"));
        let after = matches!(last_syllabic.as_deref(), Some("begin" | "middle"));
        Some(
            match (before, after) {
                (false, false) => "single",
                (false, true) => "begin",
                (true, false) => "end",
                (true, true) => "middle",
            }
            .to_string(),
        )
    } else {
        first_syllabic
    };
    let number: u32 = c.attribute("number").map(int).transpose()?.unwrap_or(1);
    if number == 0 || number > 64 {
        return refuse(Code::Lyric);
    }
    Ok(Lyric {
        number,
        name: c.attribute("name").map(str::to_string),
        syllabic,
        text,
        extend: child(c, "extend").is_some(),
        above: c.attribute("placement") == Some("above"),
    })
}

fn direction(c: Node, divisions: Option<i64>) -> R<(Dir, Frac)> {
    check(
        c,
        &[
            "direction-type",
            "offset",
            "staff",
            "sound",
            "voice",
            "level",
        ],
        "direction",
    )?;
    let mut types = Vec::new();
    for t in elements(c).filter(|t| t.tag_name().name() == "direction-type") {
        check(
            t,
            &[
                "words",
                "rehearsal",
                "dynamics",
                "wedge",
                "dashes",
                "pedal",
                "metronome",
                "octave-shift",
                "segno",
                "coda",
            ],
            "direction-type",
        )?;
        for e in elements(t) {
            types.push(match e.tag_name().name() {
                "words" => DirType::Words {
                    text: text_of(e),
                    italic: e.attribute("font-style") == Some("italic"),
                    bold: e.attribute("font-weight") == Some("bold"),
                },
                "rehearsal" => DirType::Rehearsal(text_of(e)),
                "dynamics" => {
                    let mut names = Vec::new();
                    for d in elements(e) {
                        names.push(match d.tag_name().name() {
                            "other-dynamics" => text_of(d).trim().to_string(),
                            other => other.to_string(),
                        });
                    }
                    DirType::Dynamics(names)
                }
                "wedge" => DirType::Wedge {
                    side: match e.attribute("type") {
                        Some("crescendo") => Some(true),
                        Some("diminuendo") => Some(false),
                        Some("stop") => None,
                        _ => return structure(),
                    },
                    number: number_attr(e)?,
                    niente: attr_yes(e, "niente"),
                },
                "dashes" => DirType::Dashes {
                    side: side(e)?,
                    number: number_attr(e)?,
                },
                "pedal" => DirType::Pedal {
                    kind: e.attribute("type").unwrap_or("").to_string(),
                    line: attr_yes(e, "line"),
                    sign: e.attribute("sign") != Some("no"),
                },
                "metronome" => {
                    check(
                        e,
                        &[
                            "beat-unit",
                            "beat-unit-dot",
                            "per-minute",
                            "metronome-note",
                            "metronome-relation",
                        ],
                        "metronome",
                    )?;
                    if child(e, "metronome-note").is_some()
                        || child(e, "metronome-relation").is_some()
                        || elements(e)
                            .filter(|u| u.tag_name().name() == "beat-unit")
                            .count()
                            != 1
                    {
                        return refuse(Code::Metronome);
                    }
                    DirType::Metronome {
                        unit: child_text(e, "beat-unit").unwrap_or_default(),
                        dots: elements(e)
                            .filter(|u| u.tag_name().name() == "beat-unit-dot")
                            .count() as u8,
                        per_minute: child_text(e, "per-minute").unwrap_or_default(),
                        visible: e.attribute("print-object") != Some("no"),
                    }
                }
                "octave-shift" => DirType::OctaveShift {
                    kind: e.attribute("type").unwrap_or("").to_string(),
                    size: e.attribute("size").map(int).transpose()?.unwrap_or(8),
                    number: number_attr(e)?,
                },
                "segno" => DirType::Segno,
                _ => DirType::Coda,
            });
        }
    }
    let below = match c.attribute("placement") {
        Some("below") => Some(true),
        Some("above") => Some(false),
        _ => None,
    };
    let dir = Dir {
        staff: staff_of(c)?,
        below,
        types,
        sound: child(c, "sound").map(sound).transpose()?,
    };
    Ok((dir, offset(c, divisions)?))
}

fn sound(c: Node) -> R<Sound> {
    check(
        c,
        &["midi-instrument", "midi-device", "play", "offset"],
        "sound",
    )?;
    let num = |a: &str| -> R<Option<f64>> {
        c.attribute(a)
            .map(|v| v.parse::<f64>().map_err(|_| Refusal::new(Code::Structure)))
            .transpose()
    };
    let s = Sound {
        tempo: num("tempo")?,
        dynamics: num("dynamics")?,
        dacapo: attr_yes(c, "dacapo"),
        dalsegno: c.attribute("dalsegno").map(str::to_string),
        segno: c.attribute("segno").map(str::to_string),
        coda: c.attribute("coda").map(str::to_string),
        tocoda: c.attribute("tocoda").map(str::to_string),
        fine: c.attribute("fine").is_some(),
        sostenuto: c.attribute("sostenuto-pedal").is_some(),
        midi_instrument: child(c, "midi-instrument")
            .and_then(|m| m.attribute("id").map(str::to_string)),
    };
    if s.tempo.is_some_and(|t| !(t > 0.0 && t < 10_000.0)) {
        return refuse(Code::Limit);
    }
    Ok(s)
}

fn harmony(c: Node, divisions: Option<i64>) -> R<(Harmony, Frac)> {
    check(
        c,
        &["root", "kind", "bass", "degree", "offset", "staff"],
        "harmony",
    )?;
    let root = match child(c, "root") {
        Some(r) => {
            check(r, &["root-step", "root-alter"], "root")?;
            Some((
                step_of(&child_text(r, "root-step").unwrap_or_default())?,
                alter_of(r, "root-alter")?,
            ))
        }
        None => None,
    };
    let bass = match child(c, "bass") {
        Some(b) => {
            check(b, &["bass-step", "bass-alter"], "bass")?;
            Some((
                step_of(&child_text(b, "bass-step").unwrap_or_default())?,
                alter_of(b, "bass-alter")?,
            ))
        }
        None => None,
    };
    let mut degrees = Vec::new();
    for d in elements(c).filter(|d| d.tag_name().name() == "degree") {
        check(
            d,
            &["degree-value", "degree-alter", "degree-type"],
            "degree",
        )?;
        degrees.push((
            int_child(d, "degree-value")?.ok_or_else(|| Refusal::new(Code::Harmony))?,
            alter_of(d, "degree-alter")?,
            child_text(d, "degree-type").unwrap_or_default(),
            d.attribute("print-object") != Some("no"),
        ));
    }
    let kind = child(c, "kind").ok_or_else(|| Refusal::new(Code::Harmony))?;
    let h = Harmony {
        staff: staff_of(c)?,
        root,
        kind: text_of(kind).trim().to_string(),
        text: kind.attribute("text").map(str::to_string),
        bass,
        degrees,
        visible: c.attribute("print-object") != Some("no"),
    };
    Ok((h, offset(c, divisions)?))
}

fn barline(c: Node) -> R<Barline> {
    check(
        c,
        &["bar-style", "repeat", "ending", "fermata", "segno", "coda"],
        "barline",
    )?;
    if child(c, "fermata").is_some() || child(c, "segno").is_some() || child(c, "coda").is_some() {
        return refuse(Code::Barline);
    }
    let right = match c.attribute("location") {
        None | Some("right") => true,
        Some("left") => false,
        Some(_) => return refuse(Code::Barline),
    };
    let repeat = match child(c, "repeat") {
        Some(r) => Some((
            r.attribute("direction") == Some("forward"),
            r.attribute("times").map(int).transpose()?.unwrap_or(2),
        )),
        None => None,
    };
    let ending = child(c, "ending").map(|e| {
        (
            e.attribute("number").unwrap_or("").to_string(),
            e.attribute("type").unwrap_or("").to_string(),
            text_of(e).trim().to_string(),
        )
    });
    Ok(Barline {
        right,
        style: child_text(c, "bar-style"),
        repeat,
        ending,
    })
}
