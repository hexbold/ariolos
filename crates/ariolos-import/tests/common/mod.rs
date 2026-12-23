//! Test support of the import tests: the fixture files of this crate, small MusicXML and .mxl
//! builders, the source checks an import has to pass, the note check against the reference
//! MIDI of an imported text, and the exporter call of the round trips.

#![allow(dead_code)]

/// Standard MIDI File byte builder of the MIDI import tests.
pub mod smf;
/// Short LilyPond sources of the round-trip tests.
pub mod sources;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ariolos_import::check::{self, CheckResult};
use ariolos_import::{read_musicxml, ImportResult, Options};
use ariolos_score::frac::Frac;
use ariolos_score::model::{Bar, Item, Score, Top};
use ariolos_score::vocab::{dur_value, item_length};

/// `tests/fixtures` of this crate.
pub fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

pub fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(fixture_dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

pub fn read(data: &[u8]) -> ImportResult {
    read_with(data, &Options::default())
}

pub fn read_with(data: &[u8], opts: &Options) -> ImportResult {
    read_musicxml(data, opts).unwrap_or_else(|e| panic!("import failed: {e}"))
}

/// Options of a MuseScore MIDI-import file: track names and the MIDI source label.
pub fn midi_options() -> Options {
    Options {
        track_names: true,
        source_label: "MIDI".to_string(),
        ..Options::default()
    }
}

/// A note of [`piano_xml`]: (step, octave, quarters, extra xml); step `r` is a rest.
pub type PianoNote<'a> = (&'a str, i64, i64, &'a str);
/// One voice of a measure of [`piano_xml`]: (staff, voice, notes).
pub type PianoVoice<'a> = (i64, &'a str, Vec<PianoNote<'a>>);

/// A two-staff piano part; per measure its voices, each in sequence from the
/// measure start.
pub fn piano_xml(measures: &[Vec<PianoVoice<'_>>]) -> Vec<u8> {
    let mut body = String::new();
    for (i, streams) in measures.iter().enumerate() {
        body.push_str(&format!("<measure number=\"{}\">", i + 1));
        if i == 0 {
            body.push_str(
                "<attributes><divisions>1</divisions><time><beats>4</beats>\
                 <beat-type>4</beat-type></time><staves>2</staves><clef number=\"1\">\
                 <sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign>\
                 <line>4</line></clef></attributes>",
            );
        }
        for (k, (staff, voice, notes)) in streams.iter().enumerate() {
            if k > 0 {
                body.push_str("<backup><duration>4</duration></backup>");
            }
            for (step, octave, q, extra) in notes {
                let pitch = if *step == "r" {
                    "<rest/>".to_string()
                } else {
                    format!("<pitch><step>{step}</step><octave>{octave}</octave></pitch>")
                };
                body.push_str(&format!(
                    "<note>{pitch}<duration>{q}</duration>{extra}<voice>{voice}</voice>\
                     <staff>{staff}</staff></note>"
                ));
            }
        }
        body.push_str("</measure>");
    }
    format!(
        "<?xml version=\"1.0\"?><score-partwise><part-list><score-part id=\"P1\">\
         <part-name>Piano</part-name></score-part></part-list><part id=\"P1\">{body}</part>\
         </score-partwise>"
    )
    .into_bytes()
}

/// A score of `(id, name, measures)` parts, each measure an XML body; divisions 1, 4/4 in bar 1.
pub fn parts_xml(parts: &[(&str, &str, &[&str])]) -> Vec<u8> {
    let mut list = String::new();
    let mut body = String::new();
    for (id, name, measures) in parts {
        list.push_str(&format!(
            "<score-part id=\"{id}\"><part-name>{name}</part-name></score-part>"
        ));
        body.push_str(&format!("<part id=\"{id}\">"));
        for (i, m) in measures.iter().enumerate() {
            let head = if i == 0 {
                "<attributes><divisions>1</divisions><time><beats>4</beats>\
                 <beat-type>4</beat-type></time></attributes>"
            } else {
                ""
            };
            body.push_str(&format!(
                "<measure number=\"{}\">{head}{m}</measure>",
                i + 1
            ));
        }
        body.push_str("</part>");
    }
    format!(
        "<?xml version=\"1.0\"?><score-partwise><part-list>{list}</part-list>{body}\
         </score-partwise>"
    )
    .into_bytes()
}

/// `<attributes>` with a key and a transposition.
pub fn key_tr(fifths: i64, transpose: &str) -> String {
    format!("<attributes><key><fifths>{fifths}</fifths></key><transpose>{transpose}</transpose></attributes>")
}

/// Quarter notes `(step, alter, octave)`.
pub fn quarters(notes: &[(&str, i64, i64)]) -> String {
    notes
        .iter()
        .map(|(step, alter, octave)| {
            format!(
                "<note><pitch><step>{step}</step><alter>{alter}</alter><octave>{octave}</octave>\
                 </pitch><duration>1</duration><type>quarter</type></note>"
            )
        })
        .collect()
}

// ---- .mxl --------------------------------------------------------------------------------------

fn crc32(data: &[u8]) -> u32 {
    let table: Vec<u32> = (0..256u32)
        .map(|n| {
            (0..8).fold(n, |c, _| {
                if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                }
            })
        })
        .collect();
    !data.iter().fold(!0u32, |c, &b| {
        table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8)
    })
}

/// A deflated zip with `META-INF/container.xml` naming the first member (when
/// `container`), then the members.
pub fn mxl(members: &[(&str, &[u8])], container: bool) -> Vec<u8> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    if container {
        let xml = format!(
            "<?xml version=\"1.0\"?><container><rootfiles><rootfile full-path=\"{}\" \
             media-type=\"application/vnd.recordare.musicxml+xml\"/></rootfiles></container>",
            members[0].0
        );
        entries.push(("META-INF/container.xml".to_string(), xml.into_bytes()));
    }
    for (name, data) in members {
        entries.push((name.to_string(), data.to_vec()));
    }
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in &entries {
        let packed = miniz_oxide::deflate::compress_to_vec(data, 1);
        let crc = crc32(data);
        let offset = out.len() as u32;
        let fields = |sig: u32, central_dir: bool| {
            let mut h = sig.to_le_bytes().to_vec();
            if central_dir {
                h.extend(20u16.to_le_bytes());
            }
            h.extend(20u16.to_le_bytes());
            h.extend(0u16.to_le_bytes()); // flags
            h.extend(8u16.to_le_bytes()); // deflate
            h.extend(0u16.to_le_bytes()); // time
            h.extend(0x21u16.to_le_bytes()); // 1980-01-01
            h.extend(crc.to_le_bytes());
            h.extend((packed.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes()); // extra
            h
        };
        out.extend(fields(0x0403_4b50, false));
        out.extend(name.as_bytes());
        out.extend(&packed);
        let mut c = fields(0x0201_4b50, true);
        c.extend([0u8; 8]); // comment length, disk, internal and external attributes
        c.extend([0u8; 2]);
        c.extend(offset.to_le_bytes());
        c.extend(name.as_bytes());
        central.push(c);
    }
    let cd_offset = out.len() as u32;
    let cd: Vec<u8> = central.concat();
    out.extend(&cd);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((cd.len() as u32).to_le_bytes());
    out.extend(cd_offset.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

// ---- source checks an import has to pass -------------------------------------------------------

/// `source` with comment bodies and string interiors blanked.
fn blank_inert(source: &str) -> Vec<char> {
    let s: Vec<char> = source.chars().collect();
    let mut out = s.clone();
    let (mut i, n) = (0, s.len());
    #[derive(PartialEq)]
    enum St {
        Normal,
        Str,
        Line,
        Block,
    }
    let mut state = St::Normal;
    while i < n {
        let ch = s[i];
        match state {
            St::Normal => {
                if ch == '"' {
                    state = St::Str;
                } else if ch == '%' {
                    if i + 1 < n && s[i + 1] == '{' {
                        state = St::Block;
                        i += 1;
                    } else {
                        state = St::Line;
                    }
                }
            }
            St::Str => {
                if ch == '\\' && i + 1 < n {
                    out[i] = ' ';
                    out[i + 1] = if s[i + 1] == '\n' { '\n' } else { ' ' };
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    state = St::Normal;
                } else if ch != '\n' {
                    out[i] = ' ';
                }
            }
            St::Line => {
                if ch == '\n' {
                    state = St::Normal;
                } else {
                    out[i] = ' ';
                }
            }
            St::Block => {
                if ch == '%' && i + 1 < n && s[i + 1] == '}' {
                    state = St::Normal;
                    i += 1;
                } else if ch != '\n' {
                    out[i] = ' ';
                }
            }
        }
        i += 1;
    }
    out
}

/// `None` when the source has no Scheme gateway and no resource directive
/// outside comments and strings.
pub fn guard(source: &str) -> Option<&'static str> {
    let b = blank_inert(source);
    let after_space = |mut i: usize| {
        while i < b.len() && b[i].is_whitespace() {
            i += 1;
        }
        i
    };
    for (i, &c) in b.iter().enumerate() {
        if c != '#' && c != '$' {
            continue;
        }
        let k = after_space(i + 1);
        // `#(`, `` #` ``, and `#` before a Guile comment (`;`, `#;`, `#|`, `#!`), which Guile
        // skips before it reads the expression after it.
        let gateway = match b.get(k) {
            Some('(' | '`' | ';') => true,
            Some('#') => matches!(b.get(k + 1), Some(';' | '|' | '!')),
            _ => false,
        };
        if gateway {
            return Some("embedded Scheme");
        }
    }
    let text: String = b.iter().collect();
    for word in [
        "\\scheme",
        "\\with-url",
        "\\epsfile",
        "\\image",
        "\\verbatim-file",
    ] {
        for (at, _) in text.match_indices(word) {
            let next = text[at + word.len()..].chars().next();
            if !next.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                return Some("forbidden directive");
            }
        }
    }
    None
}

/// The bar-length rule along the measures: every bar lasts its `\time` (or
/// `\partial`), the meter carried per stream from bar to bar. Returns `stream.label` of each
/// bar that does not.
pub fn bar_length_findings(m: &Score) -> Vec<String> {
    let mut out = Vec::new();
    for stream in &m.streams {
        let mut time = Frac::int(1);
        for meas in &m.measures {
            let Some(Bar::Structured(bar)) = meas.bars.get(stream) else {
                continue;
            };
            let mut partial = None;
            let mut k = 0;
            let apply = |it: &Item, time: &mut Frac, partial: &mut Option<Frac>| match it {
                Item::Time(t) => {
                    let (a, b) = t.value.split_once('/').unwrap();
                    *time = Frac::new(a.parse().unwrap(), b.parse().unwrap()).unwrap();
                }
                Item::Verbatim(v) if v.kind == "time" => {
                    let tail = v.lily.rsplit(' ').next().unwrap_or("");
                    if let Some((a, b)) = tail.split_once('/') {
                        *time = Frac::new(a.parse().unwrap(), b.parse().unwrap()).unwrap();
                    }
                }
                Item::Partial(p) => *partial = dur_value(&p.dur),
                _ => {}
            };
            while k < bar.items.len()
                && item_length(&bar.items[k]).unwrap() == Frac::ZERO
                && !matches!(
                    bar.items[k],
                    Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_)
                )
            {
                apply(&bar.items[k], &mut time, &mut partial);
                k += 1;
            }
            let expected = partial.take().unwrap_or(time);
            let actual = bar
                .items
                .iter()
                .try_fold(Frac::ZERO, |acc, it| {
                    acc.checked_add(item_length(it).unwrap())
                })
                .unwrap();
            for it in &bar.items[k..] {
                apply(it, &mut time, &mut partial);
            }
            if actual != expected {
                out.push(format!("{stream}.{}", meas.label));
            }
        }
    }
    out
}

fn timed_items(it: &Item, count: &mut usize) {
    match it {
        Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_) => {
            *count += 1
        }
        Item::Lyrics(_) => {}
        Item::Tuplet(t) => t.items.iter().for_each(|x| timed_items(x, count)),
        Item::Grace(g) => g.items.iter().for_each(|x| timed_items(x, count)),
        Item::Sim(g) | Item::Seq(g) => g.items.iter().for_each(|x| timed_items(x, count)),
        Item::Context(c) => timed_items(&c.music, count),
        Item::Repeat(r) => {
            timed_items(&r.music, count);
            for a in r.alternatives.iter().flatten() {
                timed_items(a, count);
            }
        }
        Item::Lyricsto(l) => timed_items(&l.music, count),
        Item::Mode(m) => timed_items(&m.music, count),
        _ => {}
    }
}

/// The number of timed events outside the bars (none are allowed).
pub fn outside_bar_events(m: &Score) -> usize {
    let mut count = 0;
    for top in m.head.iter().chain(&m.tail) {
        match top {
            Top::Assign(a) => timed_items(&a.value, &mut count),
            Top::Expr(e) => timed_items(&e.value, &mut count),
            Top::Score(s) => {
                for e in &s.items {
                    if let ariolos_score::model::ScoreEntry::Item(it) = e {
                        timed_items(it, &mut count);
                    }
                }
            }
            _ => {}
        }
    }
    count
}

// ---- reference MIDI --------------------------------------------------------------------------

/// The MIDI of `text` as the MIDI writer plays it in its reference reading: written lengths on
/// the exact grid, a conductor track, then one track per staff named after its part.
pub fn reference_midi(text: &str) -> Vec<u8> {
    ariolos_midi::render_source_with(text, &ariolos_midi::Options::reference())
        .unwrap_or_else(|e| panic!("the MIDI writer refuses the text: {e:?}\n{text}"))
        .midi
}

/// The note check of an import against the reference MIDI of its own text. The check maps a
/// track to its part by the track name, so the notes of every staff track are written again
/// under the id of the part the track belongs to (the parts in order, a track per staff).
pub fn verify(res: &ImportResult) -> CheckResult {
    let (ppq, tracks) = check::read_midi_tracks(&reference_midi(&res.text)).unwrap();
    let mut tracks = tracks.into_iter().skip(1);
    let mut file = smf::Smf::format1(u16::try_from(ppq).unwrap());
    let mut ids = BTreeMap::new();
    let mut names = BTreeMap::new();
    for p in &res.parts {
        for _ in 0..p.staves {
            let (name, notes) = tracks.next().expect("a track per staff");
            assert_eq!(name, p.label, "the track of part {}", p.id);
            let mut track = smf::Track::new().name(0, &p.id);
            for (on, key, dur) in notes {
                track = track.note(on as u64, dur as u64, 0, key as u8, 80);
            }
            file = file.track(track);
        }
        ids.insert(p.id.clone(), p.id.clone());
        names.insert(p.id.clone(), p.label.clone());
    }
    assert_eq!(tracks.count(), 0, "a track without a part");
    check::check(
        &res.source_notes,
        &file.bytes(),
        &ids,
        &names,
        &res.bar_starts,
        check::MAX_DETAILS,
    )
    .expect("the rebuilt MIDI reads")
}

/// Every `(on, key)` of a MIDI file, sorted.
pub fn all_notes(midi: &[u8]) -> Vec<(i64, i64)> {
    let (_, tracks) = check::read_midi_tracks(midi).unwrap();
    let mut out: Vec<(i64, i64)> = tracks
        .iter()
        .flat_map(|(_, notes)| notes.iter().map(|&(on, key, _)| (on, key)))
        .collect();
    out.sort_unstable();
    out
}

/// The MusicXML the exporter writes for LilyPond source, or its refusal.
pub fn export_ly(text: &str) -> Result<Vec<u8>, String> {
    let reply = ariolos_musicxml::export_source(text).map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
    Ok(v["musicxml"].as_str().unwrap().as_bytes().to_vec())
}
