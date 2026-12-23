//! The strict gate on the importers' output: the MusicXML files of `tests/fixtures/musicxml`,
//! two small MIDI files built here, and one small MusicXML file per construct the importer
//! writes and per entry of its instrument catalogue are imported, and the text passes the gate
//! with no error.
//!
//! The importer prints barwise LilyPond in its own layout: clef, key and time inside the first
//! bar, staff names in `\with` of each staff, bar header comments. Strict notation wants them
//! elsewhere (`bar.placement`, `part.with`), and the LilyPond import
//! (`ariolos_lyimport::import_ly`) rewrites exactly those spellings. So the importer's text
//! goes through the LilyPond import, which ends in [`strict::check`], and the import may only
//! make the layout rewrites of [`LAYOUT_REWRITES`]: any other rewrite means the importer wrote
//! a construct strict notation spells otherwise. The converted text is checked again with
//! [`strict::check_source`], and the gate must be able to engrave every converted score.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_import::{catalogue, read_midi, read_musicxml, written, MidiOptions, Options};
use ariolos_lyimport::{import_ly, strict, LyError};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/musicxml")
}

/// The LilyPond import's rewrites of the importer's layout, which every import needs:
/// bar header comments, clef, key, time, tempo and voice roles moved from the first bar into
/// the assemblies, LilyPond's default clef written where a staff states none,
/// `midiInstrument` and staff names moved into the staff's `\with`, the commands at a bar
/// line put in order.
const LAYOUT_REWRITES: &[&str] = &[
    "ly.bar_header",
    "ly.heads_added",
    "ly.heads_default",
    "ly.heads_moved",
    "ly.heads_ordered",
    "ly.with",
];

/// Non-blocking warnings for an accepted import.
const WARNINGS: &[&str] = &[
    "bar.rest",
    "clef.octave",
    "label.group",
    "label.missing",
    "lyrics.count",
];

/// What is wrong with the import of `text`, if anything.
fn gate(text: &str) -> Option<String> {
    let r = match import_ly(text, &ariolos_lyimport::Options::default()) {
        Ok(r) => r,
        Err(LyError::Refused(v)) => {
            let codes: Vec<String> = v.iter().map(shown).collect();
            return Some(format!("refused: {}", codes.join(", ")));
        }
        Err(e) => return Some(format!("failed: {e}")),
    };
    let mut wrong = Vec::new();
    for e in &r.report {
        if !LAYOUT_REWRITES.contains(&e.code.as_str()) {
            wrong.push(format!("rewrite {} {:?}", e.code, e.details));
        }
    }
    for w in &r.warnings {
        if !WARNINGS.contains(&w.code.as_str()) {
            wrong.push(format!("warning {}", shown(w)));
        }
    }
    if !r.engravable {
        wrong.push("not engravable".to_string());
    }
    match strict::check_source(&r.text) {
        Ok(v) => wrong.extend(v.errors.iter().map(|e| format!("error {}", shown(e)))),
        Err(e) => wrong.push(format!("converted text does not parse: {e:?}")),
    }
    (!wrong.is_empty()).then(|| wrong.join("; "))
}

fn shown(i: &ariolos_lyimport::Issue) -> String {
    format!(
        "{}{}{}",
        i.code,
        i.what.as_deref().map_or(String::new(), |w| format!(" {w}")),
        i.at.as_deref().map_or(String::new(), |a| format!(" @{a}"))
    )
}

fn import(data: &[u8], opts: &Options) -> Result<String, String> {
    read_musicxml(data, opts)
        .map(|r| r.text)
        .map_err(|e| format!("import failed: {e}"))
}

fn check_all(cases: &[(String, Result<String, String>)]) {
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|(name, text)| match text {
            Ok(t) => gate(t).map(|w| format!("{name}: {w}")),
            Err(e) => Some(format!("{name}: {e}")),
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} imports:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// A MIDI variable-length quantity.
fn vlq(mut n: u32) -> Vec<u8> {
    let mut out = vec![(n & 0x7f) as u8];
    n >>= 7;
    while n > 0 {
        out.insert(0, (n & 0x7f) as u8 | 0x80);
        n >>= 7;
    }
    out
}

/// A track chunk of `events`, each (ticks since the event before, its bytes), with the end of
/// track after the last one.
fn track(events: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (delta, bytes) in events {
        body.extend(vlq(*delta));
        body.extend(bytes);
    }
    body.extend([0x00, 0xff, 0x2f, 0x00]);
    let mut out = b"MTrk".to_vec();
    out.extend((body.len() as u32).to_be_bytes());
    out.extend(body);
    out
}

/// A meta event of `kind` with `data`.
fn meta(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xff, kind];
    out.extend(vlq(data.len() as u32));
    out.extend(data);
    out
}

/// Ticks per quarter of the MIDI files built here.
const PPQ: u32 = 480;

/// A format 1 file of `tracks`.
fn midi_file(tracks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend((tracks.len() as u16).to_be_bytes());
    out.extend((PPQ as u16).to_be_bytes());
    for t in tracks {
        out.extend(t);
    }
    out
}

/// `notes` (key, length in ticks) one after the other on `channel`, after `first`.
fn notes_track(channel: u8, first: Vec<(u32, Vec<u8>)>, notes: &[(u8, u32)]) -> Vec<u8> {
    let mut events = first;
    for (key, len) in notes {
        events.push((0, vec![0x90 | channel, *key, 80]));
        events.push((*len, vec![0x80 | channel, *key, 0]));
    }
    track(&events)
}

/// The tempo track: 4/4 (or `time`), 100 quarters a minute.
fn tempo_track(time: [u8; 4]) -> Vec<u8> {
    track(&[
        (0, meta(0x58, &time)),
        (0, meta(0x51, &600_000u32.to_be_bytes()[1..])),
    ])
}

/// Two small MIDI files: a named flute melody in 4/4, and a piano in 3/4 with a hand on each
/// of two tracks.
fn midi_cases() -> Vec<(String, Vec<u8>)> {
    let q = PPQ;
    let melody = midi_file(&[
        tempo_track([4, 2, 24, 8]),
        notes_track(
            0,
            vec![(0, meta(0x03, b"Flute")), (0, vec![0xc0, 73])],
            &[
                (72, q),
                (74, q),
                (76, q),
                (77, q),
                (79, 2 * q),
                (76, 2 * q),
                (72, 4 * q),
            ],
        ),
    ]);
    let piano = midi_file(&[
        tempo_track([3, 2, 24, 8]),
        notes_track(
            0,
            vec![(0, meta(0x03, b"Piano")), (0, vec![0xc0, 0])],
            &[(67, q), (69, q), (71, q), (72, 3 * q)],
        ),
        notes_track(
            0,
            vec![(0, meta(0x03, b"Piano"))],
            &[(48, 3 * q), (43, 3 * q)],
        ),
    ]);
    vec![
        ("melody.mid".to_string(), melody),
        ("piano.mid".to_string(), piano),
    ]
}

#[test]
fn every_import_fixture_passes_the_gate() {
    let mut names: Vec<String> = std::fs::read_dir(fixture_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".musicxml"))
        .collect();
    names.sort();
    assert_eq!(names, ["duet.musicxml", "piano.musicxml"]);
    let mut cases: Vec<(String, Result<String, String>)> = names
        .into_iter()
        .map(|name| {
            let data = std::fs::read(fixture_dir().join(&name)).unwrap();
            let text = import(&data, &Options::default());
            (name, text)
        })
        .collect();
    for (name, data) in midi_cases() {
        let text = read_midi(&data, &MidiOptions::default())
            .map(|m| m.result.text)
            .map_err(|e| format!("import failed: {e}"));
        cases.push((name, text));
    }
    check_all(&cases);
}

// ---- small MusicXML files ----------------------------------------------------------------------

/// Divisions per quarter of every small file.
const DIV: u32 = 12;

fn type_len(ty: &str) -> u32 {
    match ty {
        "maxima" => 32 * DIV,
        "long" => 16 * DIV,
        "breve" => 8 * DIV,
        "whole" => 4 * DIV,
        "half" => 2 * DIV,
        "eighth" => DIV / 2,
        "16th" => DIV / 4,
        _ => DIV,
    }
}

/// `<pitch>` of `C5`, `F#4`, `Bb3`.
fn pitch(p: &str) -> String {
    let step = &p[..1];
    let (alter, octave) = match &p[1..2] {
        "#" => (1, &p[2..]),
        "b" => (-1, &p[2..]),
        _ => (0, &p[1..]),
    };
    format!("<pitch><step>{step}</step><alter>{alter}</alter><octave>{octave}</octave></pitch>")
}

/// A note of type `ty` at `p` (a chord member when `p` starts with `+`): `more` after `<type>`
/// (dots, beams, time modification), `notations` inside `<notations>`.
fn note_full(p: &str, ty: &str, dur: u32, more: &str, notations: &str) -> String {
    let (chord, p) = match p.strip_prefix('+') {
        Some(rest) => ("<chord/>", rest),
        None => ("", p),
    };
    let notations = if notations.is_empty() {
        String::new()
    } else {
        format!("<notations>{notations}</notations>")
    };
    format!(
        "<note>{chord}{}<duration>{dur}</duration><voice>1</voice><type>{ty}</type>{more}\
         {notations}</note>",
        pitch(p)
    )
}

fn note(p: &str, ty: &str, more: &str, notations: &str) -> String {
    note_full(p, ty, type_len(ty), more, notations)
}

/// A quarter C5 with `notations`.
fn q(notations: &str) -> String {
    note("C5", "quarter", "", notations)
}

fn rest(ty: &str) -> String {
    format!(
        "<note><rest/><duration>{}</duration><voice>1</voice><type>{ty}</type></note>",
        type_len(ty)
    )
}

/// Four quarters: `first` and three C5.
fn bar_of(first: &str) -> String {
    format!("{first}{}{}{}", q(""), q(""), q(""))
}

/// A one-part score (part `P1`, `name`), divisions [`DIV`], 4/4 unless `attrs` has a time;
/// `attrs` goes into the first measure's `<attributes>`.
fn score(name: &str, attrs: &str, measures: &[String]) -> Vec<u8> {
    score_with(name, "", attrs, measures)
}

fn score_with(name: &str, part_list_extra: &str, attrs: &str, measures: &[String]) -> Vec<u8> {
    let key = if attrs.contains("<key") {
        ""
    } else {
        "<key><fifths>0</fifths></key>"
    };
    let clef = if attrs.contains("<clef") {
        ""
    } else {
        "<clef><sign>G</sign><line>2</line></clef>"
    };
    let time = if attrs.contains("<time") {
        ""
    } else {
        "<time><beats>4</beats><beat-type>4</beat-type></time>"
    };
    let mut body = String::new();
    for (i, m) in measures.iter().enumerate() {
        let head = if i == 0 {
            format!("<attributes><divisions>{DIV}</divisions>{key}{time}{clef}{attrs}</attributes>")
        } else {
            String::new()
        };
        body.push_str(&format!(
            "<measure number=\"{}\">{head}{m}</measure>",
            i + 1
        ));
    }
    format!(
        "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part id=\"P1\">\
         <part-name>{name}</part-name>{part_list_extra}</score-part></part-list><part id=\"P1\">\
         {body}</part></score-partwise>"
    )
    .into_bytes()
}

/// A direction before the first of four quarters.
fn direction(kind: &str, sound: &str) -> String {
    format!(
        "<direction placement=\"above\"><direction-type>{kind}</direction-type>{sound}\
         </direction>"
    )
}

/// A drum note of GM key `key` (an unpitched note of instrument `I<key>`).
fn drum_note(key: i64, ty: &str, voice: u32) -> String {
    format!(
        "<note><unpitched><display-step>C</display-step><display-octave>5</display-octave>\
         </unpitched><duration>{}</duration><instrument id=\"I{key}\"/><voice>{voice}</voice>\
         <type>{ty}</type></note>",
        type_len(ty)
    )
}

fn drum_score(keys: &[i64], measures: &[String]) -> Vec<u8> {
    let list: String = keys
        .iter()
        .map(|k| {
            format!(
                "<score-instrument id=\"I{k}\"><instrument-name>k{k}</instrument-name>\
                 </score-instrument><midi-instrument id=\"I{k}\"><midi-channel>10</midi-channel>\
                 <midi-unpitched>{}</midi-unpitched></midi-instrument>",
                k + 1
            )
        })
        .collect();
    score_with(
        "Drums",
        &list,
        "<clef><sign>percussion</sign></clef>",
        measures,
    )
}

fn m(parts: &[String]) -> String {
    parts.concat()
}

#[test]
fn imported_slashed_graces_pass_the_gate_without_pending() {
    for count in [1, 3] {
        let grace = "<note><grace slash=\"yes\"/><pitch><step>D</step><octave>5</octave></pitch>\
                     <voice>1</voice><type>16th</type></note>";
        let measure = format!("{}{}", grace.repeat(count), note("C5", "whole", "", ""));
        let xml = score("Violin", "", &[measure]);
        let imported = import(&xml, &Options::default()).expect("MusicXML imports");
        let result = import_ly(&imported, &Default::default()).expect("strict rewrite");
        assert!(result.text.contains("\\slashedGrace {"), "{}", result.text);
        assert!(!result.text.contains("\\acciaccatura"), "{}", result.text);
        assert!(result.engravable, "{count} graces: {:?}", result.warnings);
        assert!(
            result
                .warnings
                .iter()
                .all(|warning| warning.code != "later"),
            "{count} graces: {:?}",
            result.warnings
        );
        assert_eq!(gate(&imported), None, "{count} graces: {imported}");
    }
}

#[test]
fn imported_verse_labels_and_elisions_pass_the_gate_without_pending() {
    for (case, attrs, content, label, text) in [
        (
            "name before number",
            r#"number="1" name="First""#,
            "<text>in the</text><elision/><text>air</text>",
            Some("First"),
            "in the~air",
        ),
        (
            "number without name",
            r#"number="2""#,
            "<text>che</text><elision/><text>a</text>",
            Some("2"),
            "che~a",
        ),
        (
            "styled text without elision",
            r#"number="3" name="Third""#,
            "<text>to</text><text font-style=\"italic\">gether</text>",
            Some("Third"),
            "together",
        ),
        ("no label", "", "<text>Sing</text>", None, "Sing"),
    ] {
        let lyric = format!("<lyric {attrs}><syllabic>single</syllabic>{content}</lyric>");
        let xml = score("Voice", "", &[note("C5", "whole", &lyric, "")]);
        let imported = import(&xml, &Options::default()).expect("MusicXML imports");
        assert_eq!(gate(&imported), None, "{case}: {imported}");
        let strict = import_ly(&imported, &Default::default()).expect("strict rewrite");
        assert!(strict.engravable, "{case}: {:?}", strict.warnings);
        assert!(
            strict.warnings.iter().all(|w| w.code != "later"),
            "{case}: {:?}",
            strict.warnings
        );
        assert!(strict.text.contains(text), "{case}: {}", strict.text);
        if let Some(label) = label {
            assert!(
                strict.text.contains(&format!("\\set stanza = \"{label}\"")),
                "{case}: {}",
                strict.text
            );
        } else {
            assert!(
                !strict.text.contains("\\set stanza"),
                "{case}: {}",
                strict.text
            );
        }
    }
}

/// One small file per construct the reader and builder write, by the MusicXML that asks for
/// it: notations, directions, attributes, bar lines, lyrics, chord symbols, voices, drums.
fn construct_cases() -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut one = |name: &str, measures: Vec<String>| {
        out.push((name.to_string(), score("Violin", "", &measures)));
    };
    for tag in [
        "accent",
        "strong-accent",
        "staccato",
        "tenuto",
        "detached-legato",
        "staccatissimo",
        "spiccato",
        "breath-mark",
        "caesura",
        "scoop",
    ] {
        one(
            &format!("articulation {tag}"),
            vec![bar_of(&q(&format!(
                "<articulations><{tag}/></articulations>"
            )))],
        );
    }
    one(
        "articulation espressivo",
        vec![bar_of(&q(
            "<articulations><other-articulation>espressivo</other-articulation></articulations>",
        ))],
    );
    one(
        "breath mark and caesura on one note",
        vec![bar_of(&q(
            "<articulations><breath-mark/><caesura/></articulations>",
        ))],
    );
    one(
        "breath mark on a whole-bar rest and on a cue note",
        vec![
            "<note><rest measure=\"yes\"/><duration>48</duration><voice>1</voice><notations>\
             <articulations><breath-mark/></articulations></notations></note>"
                .to_string(),
            m(&[
                "<note><cue/><pitch><step>C</step><octave>5</octave></pitch><duration>12\
                 </duration><voice>1</voice><type>quarter</type><notations><articulations>\
                 <caesura/></articulations></notations></note>"
                    .to_string(),
                q(""),
                q(""),
                q(""),
            ]),
        ],
    );
    one(
        "breath mark at the end of a bar",
        vec![
            m(&[
                q(""),
                q(""),
                q(""),
                q("<articulations><breath-mark/></articulations>"),
            ]),
            bar_of(&q("")),
        ],
    );
    for tag in [
        "trill-mark",
        "mordent",
        "inverted-mordent",
        "turn",
        "inverted-turn",
        "delayed-turn",
        "delayed-inverted-turn",
        "shake",
        "haydn",
    ] {
        one(
            &format!("ornament {tag}"),
            vec![bar_of(&q(&format!("<ornaments><{tag}/></ornaments>")))],
        );
    }
    one(
        "trill span",
        vec![m(&[
            q("<ornaments><trill-mark/><wavy-line type=\"start\"/></ornaments>"),
            q("<ornaments><wavy-line type=\"stop\"/></ornaments>"),
            q(""),
            q(""),
        ])],
    );
    for (ty, strokes) in [
        ("quarter", 3),
        ("eighth", 2),
        ("half", 1),
        ("whole", 3),
        ("16th", 2),
    ] {
        let n = note(
            "C5",
            ty,
            "",
            &format!("<ornaments><tremolo type=\"single\">{strokes}</tremolo></ornaments>"),
        );
        let mut bar = n;
        let mut left = 4 * DIV - type_len(ty);
        while left >= DIV {
            bar.push_str(&q(""));
            left -= DIV;
        }
        while left > 0 {
            bar.push_str(&note("C5", "16th", "", ""));
            left -= DIV / 4;
        }
        one(&format!("tremolo {ty} {strokes}"), vec![bar]);
    }
    one(
        "tremolo two notes",
        vec![m(&[
            note(
                "C5",
                "half",
                "",
                "<ornaments><tremolo type=\"start\">2</tremolo></ornaments>",
            ),
            note(
                "E5",
                "half",
                "",
                "<ornaments><tremolo type=\"stop\">2</tremolo></ornaments>",
            ),
        ])],
    );
    for tag in [
        "up-bow",
        "down-bow",
        "harmonic",
        "open-string",
        "stopped",
        "snap-pizzicato",
        "thumb-position",
        "pluck",
    ] {
        one(
            &format!("technical {tag}"),
            vec![bar_of(&q(&format!("<technical><{tag}/></technical>")))],
        );
    }
    for f in ["0", "1", "5", "4-5", "12", "x"] {
        one(
            &format!("fingering {f}"),
            vec![bar_of(&q(&format!(
                "<technical><fingering>{f}</fingering></technical>"
            )))],
        );
    }
    one(
        "fingering substitution",
        vec![bar_of(&q(
            "<technical><fingering>4</fingering><fingering substitution=\"yes\">5</fingering>\
             </technical>",
        ))],
    );
    one(
        "fingering on a rest",
        vec![m(&[
            "<note><rest/><duration>12</duration><voice>1</voice><type>quarter</type><notations>\
             <technical><fingering>2</fingering></technical></notations></note>"
                .to_string(),
            q(""),
            q(""),
            q(""),
        ])],
    );
    for s in ["1", "4"] {
        one(
            &format!("string {s}"),
            vec![bar_of(&q(&format!(
                "<technical><string>{s}</string></technical>"
            )))],
        );
    }
    for shape in [
        "",
        "normal",
        "angled",
        "square",
        "double-angled",
        "double-square",
        "double-dot",
        "half-curve",
        "curlew",
    ] {
        one(
            &format!("fermata {shape:?}"),
            vec![bar_of(&q(&format!("<fermata>{shape}</fermata>")))],
        );
    }
    one(
        "fermata inverted",
        vec![bar_of(&q("<fermata type=\"inverted\"/>"))],
    );
    one(
        "fermata on a whole-bar rest",
        vec![
            "<note><rest measure=\"yes\"/><duration>48</duration><voice>1</voice><notations>\
             <fermata/></notations></note>"
                .to_string(),
            bar_of(&q("")),
        ],
    );
    for d in [
        "p", "pp", "ppp", "pppp", "ppppp", "pppppp", "f", "ff", "fff", "ffff", "fffff", "ffffff",
        "mp", "mf", "sf", "sfp", "sfpp", "fp", "rf", "rfz", "sfz", "sffz", "fz", "n", "pf", "sfzp",
        "sff", "sp", "spp",
    ] {
        one(
            &format!("dynamic {d}"),
            vec![bar_of(&q(&format!("<dynamics><{d}/></dynamics>")))],
        );
        one(
            &format!("direction dynamic {d}"),
            vec![m(&[
                direction(&format!("<dynamics><{d}/></dynamics>"), ""),
                bar_of(&q("")),
            ])],
        );
    }
    for t in ["mf", "molto", "sfpp"] {
        one(
            &format!("other dynamics {t}"),
            vec![bar_of(&q(&format!(
                "<dynamics><other-dynamics>{t}</other-dynamics></dynamics>"
            )))],
        );
    }
    one(
        "arpeggio",
        vec![m(&[
            note("C5", "quarter", "", "<arpeggiate/>"),
            note("+E5", "quarter", "", "<arpeggiate/>"),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "non-arpeggio",
        vec![m(&[
            note("C5", "quarter", "", "<non-arpeggiate type=\"bottom\"/>"),
            note("+E5", "quarter", "", "<non-arpeggiate type=\"top\"/>"),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "slur",
        vec![m(&[
            q("<slur type=\"start\"/>"),
            q(""),
            q("<slur type=\"stop\"/>"),
            q(""),
        ])],
    );
    one(
        "slur over a bar line",
        vec![
            m(&[q(""), q(""), q(""), q("<slur type=\"start\"/>")]),
            bar_of(&q("<slur type=\"stop\"/>")),
        ],
    );
    one(
        "nested slurs",
        vec![m(&[
            q("<slur type=\"start\" number=\"1\"/>"),
            q("<slur type=\"start\" number=\"2\"/>"),
            q("<slur type=\"stop\" number=\"2\"/>"),
            q("<slur type=\"stop\" number=\"1\"/>"),
        ])],
    );
    one("slur unmatched", vec![bar_of(&q("<slur type=\"start\"/>"))]);
    one(
        "glissando",
        vec![m(&[
            q("<glissando type=\"start\"/>"),
            note("G5", "quarter", "", "<glissando type=\"stop\"/>"),
            q(""),
            q(""),
        ])],
    );
    one(
        "slide",
        vec![m(&[
            q("<slide type=\"start\"/>"),
            note("G5", "quarter", "", "<slide type=\"stop\"/>"),
            q(""),
            q(""),
        ])],
    );
    one(
        "tie",
        vec![m(&[
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>12</duration>\
             <tie type=\"start\"/><voice>1</voice><type>quarter</type><notations>\
             <tied type=\"start\"/></notations></note>"
                .to_string(),
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>12</duration>\
             <tie type=\"stop\"/><voice>1</voice><type>quarter</type><notations>\
             <tied type=\"stop\"/></notations></note>"
                .to_string(),
            q(""),
            q(""),
        ])],
    );
    let beam = |v: &str| format!("<beam number=\"1\">{v}</beam>");
    one(
        "beam",
        vec![m(&[
            note("C5", "eighth", &beam("begin"), ""),
            note("D5", "eighth", &beam("end"), ""),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "beam over a rest",
        vec![m(&[
            note("C5", "eighth", &beam("begin"), ""),
            rest("eighth"),
            note("D5", "eighth", &beam("continue"), ""),
            note("E5", "eighth", &beam("end"), ""),
            q(""),
            q(""),
        ])],
    );
    one(
        "beam over a bar line",
        vec![
            m(&[
                q(""),
                q(""),
                q(""),
                note("C5", "eighth", "", ""),
                note("D5", "eighth", &beam("begin"), ""),
            ]),
            m(&[
                note("E5", "eighth", &beam("end"), ""),
                note("C5", "eighth", "", ""),
                q(""),
                q(""),
                q(""),
            ]),
        ],
    );
    one(
        "beam on a quarter",
        vec![m(&[
            note("C5", "eighth", &beam("begin"), ""),
            note("D5", "quarter", &beam("continue"), ""),
            note("E5", "eighth", &beam("end"), ""),
            q(""),
            q(""),
        ])],
    );
    one(
        "beam unpaired",
        vec![m(&[
            note("C5", "eighth", &beam("begin"), ""),
            note("D5", "eighth", "", ""),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "grace",
        vec![m(&[
            "<note><grace/><pitch><step>D</step><octave>5</octave></pitch><voice>1</voice>\
             <type>eighth</type></note>"
                .to_string(),
            q(""),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "slashed grace",
        vec![m(&[
            "<note><grace slash=\"yes\"/><pitch><step>D</step><octave>5</octave></pitch>\
             <voice>1</voice><type>eighth</type></note>"
                .to_string(),
            q(""),
            q(""),
            q(""),
            q(""),
        ])],
    );
    let tm = |actual: u32, normal: u32| {
        format!(
            "<time-modification><actual-notes>{actual}</actual-notes><normal-notes>{normal}\
             </normal-notes></time-modification>"
        )
    };
    one(
        "triplet",
        vec![m(&[
            note_full(
                "C5",
                "eighth",
                DIV / 3,
                &tm(3, 2),
                "<tuplet type=\"start\"/>",
            ),
            note_full("D5", "eighth", DIV / 3, &tm(3, 2), ""),
            note_full(
                "E5",
                "eighth",
                DIV / 3,
                &tm(3, 2),
                "<tuplet type=\"stop\"/>",
            ),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "triplet without time modification",
        vec![m(&[
            note_full("C5", "eighth", DIV / 3, "", ""),
            note_full("D5", "eighth", DIV / 3, "", ""),
            note_full("E5", "eighth", DIV / 3, "", ""),
            q(""),
            q(""),
            q(""),
        ])],
    );
    one(
        "quarter triplets without type",
        vec![m(&[
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>8</duration>\
             <voice>1</voice></note>"
                .repeat(3),
            "<note><rest/><duration>24</duration><voice>1</voice></note>".to_string(),
        ])],
    );
    for (alter, name) in [
        ("0.5", "quarter sharp"),
        ("-1.5", "three-quarter flat"),
        ("1.75", "beyond"),
    ] {
        one(
            &format!("microtone {name}"),
            vec![bar_of(&format!(
                "<note><pitch><step>D</step><alter>{alter}</alter><octave>5</octave></pitch>\
                 <duration>{DIV}</duration><voice>1</voice><type>quarter</type></note>"
            ))],
        );
    }
    one(
        "fingering on a whole-bar rest",
        vec![
            "<note><rest measure=\"yes\"/><duration>48</duration><voice>1</voice><notations>\
             <technical><fingering>2</fingering></technical><fermata/></notations></note>"
                .to_string(),
            bar_of(&q("")),
        ],
    );
    one(
        "beams over a rest and a bar line",
        vec![
            m(&[
                q(""),
                q(""),
                note("C5", "eighth", &beam("begin"), ""),
                rest("eighth"),
                note("D5", "eighth", &beam("continue"), ""),
                note("E5", "eighth", &beam("continue"), ""),
            ]),
            m(&[
                note("F5", "eighth", &beam("continue"), ""),
                note("G5", "eighth", &beam("end"), ""),
                q(""),
                q(""),
                q(""),
            ]),
        ],
    );
    one(
        "pedal change on a split note",
        vec![
            m(&[
                direction("<pedal type=\"start\"/>", ""),
                q(""),
                q(""),
                q(""),
                q(""),
            ]),
            m(&[
                direction("<pedal type=\"change\"/>", ""),
                note_full("C5", "whole", 4 * DIV, "", ""),
            ]),
            m(&[direction("<pedal type=\"stop\"/>", ""), bar_of(&q(""))]),
        ],
    );
    one(
        "rehearsal and segno after the last note of a bar",
        vec![
            m(&[
                bar_of(&q("")),
                direction("<rehearsal>B</rehearsal>", ""),
                direction("<segno/>", ""),
            ]),
            m(&[bar_of(&q("")), direction("<coda/>", "")]),
        ],
    );
    let sung = |text: &str| {
        format!(
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>{DIV}</duration>\
             <voice>1</voice><type>quarter</type>{text}</note>"
        )
    };
    one(
        "lyrics with an empty syllable and an empty elision",
        vec![m(&[
            sung("<lyric number=\"1\"><syllabic>single</syllabic><text></text></lyric>"),
            sung(
                "<lyric number=\"1\"><syllabic>single</syllabic><text>a</text><elision/>\
                 <syllabic>single</syllabic><text></text></lyric>",
            ),
            sung("<lyric number=\"1\"><syllabic>single</syllabic><text>b</text></lyric>"),
            q(""),
        ])],
    );
    // Lengths that no plain value or tuplet up to 31 writes: 1/148 and 9/37 of a whole note,
    // then three quarters.
    let quarter37 = "<note><pitch><step>C</step><octave>5</octave></pitch><duration>37</duration>\
                     <voice>1</voice></note>"
        .repeat(3);
    out.push((
        "length beyond any tuplet".to_string(),
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Violin</part-name></score-part></part-list><part id=\"P1\">\
             <measure number=\"1\"><attributes><divisions>37</divisions><time><beats>4</beats>\
             <beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>5\
             </octave></pitch><duration>1</duration><voice>1</voice></note><note><pitch><step>C\
             </step><octave>5</octave></pitch><duration>36</duration><voice>1</voice></note>\
             {quarter37}</measure></part></score-partwise>"
        )
        .into_bytes(),
    ));
    out
}

/// A `<note>` in voice `voice` on staff `staff` of a two-staff part.
fn staff_note(p: &str, ty: &str, voice: u32, staff: u32) -> String {
    let head = if p == "r" {
        "<rest/>".to_string()
    } else {
        pitch(p)
    };
    format!(
        "<note>{head}<duration>{}</duration><voice>{voice}</voice><type>{ty}</type>\
         <staff>{staff}</staff></note>",
        type_len(ty)
    )
}

fn backup(len: u32) -> String {
    format!("<backup><duration>{len}</duration></backup>")
}

/// One small file per construct of the attributes, directions, bar lines, lyrics, chord
/// symbols, staves and voices.
fn structure_cases() -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let four = bar_of(&q(""));
    // clefs: every sign and line the reader names, with each octave change
    for (sign, line) in [
        ("G", 2),
        ("G", 1),
        ("F", 4),
        ("F", 3),
        ("F", 5),
        ("C", 1),
        ("C", 2),
        ("C", 3),
        ("C", 4),
        ("C", 5),
    ] {
        for octave in [0, -1, 1, -2, 2] {
            let attrs = format!(
                "<clef><sign>{sign}</sign><line>{line}</line>\
                 <clef-octave-change>{octave}</clef-octave-change></clef>"
            );
            out.push((
                format!("clef {sign}{line} {octave}"),
                score("Violin", &attrs, std::slice::from_ref(&four)),
            ));
        }
    }
    out.push((
        "clef TAB".to_string(),
        score(
            "Guitar",
            "<clef><sign>TAB</sign><line>5</line></clef>",
            std::slice::from_ref(&four),
        ),
    ));
    out.push((
        "clef change inside a bar".to_string(),
        score(
            "Cello",
            "",
            &[m(&[
                q(""),
                q(""),
                "<attributes><clef><sign>F</sign><line>4</line></clef></attributes>".to_string(),
                note("C3", "quarter", "", ""),
                note("C3", "quarter", "", ""),
            ])],
        ),
    ));
    out.push((
        "clef change after the last note".to_string(),
        score(
            "Cello",
            "",
            &[m(&[
                four.clone(),
                "<attributes><clef><sign>F</sign><line>4</line></clef></attributes>".to_string(),
            ])],
        ),
    ));
    // keys and modes
    for (fifths, mode) in [
        (0, "major"),
        (-3, "minor"),
        (2, "dorian"),
        (4, "phrygian"),
        (-1, "lydian"),
        (1, "mixolydian"),
        (5, "locrian"),
        (0, "ionian"),
        (3, "aeolian"),
        (0, "none"),
        (7, "major"),
        (-7, "major"),
        (8, "major"),
        (-8, "major"),
        (9, "minor"),
        (-7, "minor"),
    ] {
        out.push((
            format!("key {fifths} {mode}"),
            score(
                "Violin",
                &format!("<key><fifths>{fifths}</fifths><mode>{mode}</mode></key>"),
                std::slice::from_ref(&four),
            ),
        ));
    }
    out.push((
        "key change".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                format!(
                    "<attributes><key><fifths>-2</fifths></key></attributes>{}",
                    four
                ),
            ],
        ),
    ));
    // time signatures
    for (beats, beat_type, symbol, len) in [
        ("3", "4", "", 3 * DIV),
        ("6", "8", "", 3 * DIV),
        ("2+2+3", "8", "", 7 * DIV / 2),
        ("4", "4", " symbol=\"common\"", 4 * DIV),
        ("2", "2", " symbol=\"cut\"", 4 * DIV),
        ("5", "4", "", 5 * DIV),
        ("7", "8", "", 7 * DIV / 2),
    ] {
        let attrs = format!(
            "<time{symbol}><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>"
        );
        let mut bar = String::new();
        let mut left = len;
        while left >= DIV {
            bar.push_str(&q(""));
            left -= DIV;
        }
        if left > 0 {
            bar.push_str(&note_full("C5", "eighth", left, "", ""));
        }
        out.push((
            format!("time {beats}/{beat_type}{symbol}"),
            score("Violin", &attrs, &[bar]),
        ));
    }
    out.push((
        "time change".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                format!(
                    "<attributes><time><beats>3</beats><beat-type>4</beat-type></time>\
                     </attributes>{}{}{}",
                    q(""),
                    q(""),
                    q("")
                ),
            ],
        ),
    ));
    out.push((
        "pickup".to_string(),
        score("Violin", "", &[q(""), four.clone()]),
    ));
    out.push((
        "irregular bar".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                m(&[q(""), q(""), q(""), q(""), q("")]),
                four.clone(),
            ],
        ),
    ));
    // durations and rests
    out.push((
        "breve".to_string(),
        score(
            "Violin",
            "<time><beats>4</beats><beat-type>2</beat-type></time>",
            &[note("C5", "breve", "", "")],
        ),
    ));
    out.push((
        "long".to_string(),
        score(
            "Violin",
            "<time><beats>8</beats><beat-type>2</beat-type></time>",
            &[note("C5", "long", "", "")],
        ),
    ));
    out.push((
        "maxima".to_string(),
        score(
            "Violin",
            "<time><beats>16</beats><beat-type>2</beat-type></time>",
            &[note("C5", "maxima", "", "")],
        ),
    ));
    out.push((
        "dots".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                note_full("C5", "quarter", DIV * 3 / 2, "<dot/>", ""),
                note("D5", "eighth", "", ""),
                note_full("E5", "half", DIV * 7 / 4, "<dot/><dot/>", ""),
                note("F5", "16th", "", ""),
            ])],
        ),
    ));
    out.push((
        "pitched rest".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                "<note><rest><display-step>E</display-step><display-octave>5</display-octave>\
                 </rest><duration>12</duration><voice>1</voice><type>quarter</type></note>"
                    .to_string(),
                q(""),
                q(""),
                q(""),
            ])],
        ),
    ));
    out.push((
        "whole-bar rest".to_string(),
        score(
            "Violin",
            "",
            &[
                "<note><rest measure=\"yes\"/><duration>48</duration><voice>1</voice></note>"
                    .to_string(),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "multi-bar rest".to_string(),
        score(
            "Violin",
            "<measure-style><multiple-rest>2</multiple-rest></measure-style>",
            &[
                "<note><rest measure=\"yes\"/><duration>48</duration><voice>1</voice></note>"
                    .to_string(),
                "<note><rest measure=\"yes\"/><duration>48</duration><voice>1</voice></note>"
                    .to_string(),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "cue notes".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                "<note><cue/><pitch><step>C</step><octave>5</octave></pitch><duration>12\
                 </duration><voice>1</voice><type>quarter</type></note>"
                    .to_string(),
                q(""),
                q(""),
                q(""),
            ])],
        ),
    ));
    out.push((
        "chord with a doubled note".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                note("C5", "quarter", "", ""),
                note("+C5", "quarter", "", ""),
                note("+E5", "quarter", "", ""),
                q(""),
                q(""),
                q(""),
            ])],
        ),
    ));
    // directions
    let dir_cases: Vec<(&str, String)> =
        vec![
        ("words above", direction("<words>dolce</words>", "")),
        (
            "words below",
            "<direction placement=\"below\"><direction-type><words>pizz.</words>\
             </direction-type></direction>"
                .to_string(),
        ),
        (
            "words without placement",
            "<direction><direction-type><words>arco</words></direction-type></direction>"
                .to_string(),
        ),
        (
            "metronome",
            direction(
                "<metronome><beat-unit>quarter</beat-unit><per-minute>96</per-minute></metronome>",
                "<sound tempo=\"96\"/>",
            ),
        ),
        (
            "metronome dotted",
            direction(
                "<metronome><beat-unit>quarter</beat-unit><beat-unit-dot/><per-minute>60\
                 </per-minute></metronome>",
                "",
            ),
        ),
        (
            "tempo words and metronome",
            "<direction placement=\"above\"><direction-type><words>Allegro</words>\
             </direction-type><direction-type><metronome><beat-unit>quarter</beat-unit>\
             <per-minute>132</per-minute></metronome></direction-type><sound tempo=\"132\"/>\
             </direction>"
                .to_string(),
        ),
        ("tempo words only", direction("<words>Andante</words>", "<sound tempo=\"72\"/>")),
        ("sound tempo only", "<sound tempo=\"100\"/>".to_string()),
        ("rehearsal", direction("<rehearsal>A</rehearsal>", "")),
        ("segno", direction("<segno/>", "")),
        ("coda", direction("<coda/>", "")),
        ("octave shift down 8", direction("<octave-shift type=\"down\" size=\"8\"/>", "")),
        ("octave shift up 15", direction("<octave-shift type=\"up\" size=\"15\"/>", "")),
        ("pedal start", direction("<pedal type=\"start\"/>", "")),
        ("pedal stop without start", direction("<pedal type=\"stop\"/>", "")),
        ("pedal change without start", direction("<pedal type=\"change\"/>", "")),
        ("wedge crescendo", direction("<wedge type=\"crescendo\"/>", "")),
        ("wedge diminuendo", direction("<wedge type=\"diminuendo\"/>", "")),
        ("wedge stop alone", direction("<wedge type=\"stop\"/>", "")),
        ("dashes", direction("<dashes type=\"start\"/>", "")),
        ("bracket", direction("<bracket type=\"start\" line-end=\"none\"/>", "")),
        ("other direction", direction("<other-direction>x</other-direction>", "")),
        ("navigation", direction("<words>D.C. al Fine</words>", "<sound dacapo=\"yes\"/>")),
    ];
    for (name, d) in dir_cases {
        out.push((
            format!("direction {name}"),
            score("Violin", "", &[m(&[d, four.clone()]), four.clone()]),
        ));
    }
    let mid = |d: &str| m(&[q(""), q(""), d.to_string(), q(""), q("")]);
    for (name, d) in [
        ("segno", direction("<segno/>", "")),
        ("coda", direction("<coda/>", "")),
        ("rehearsal", direction("<rehearsal>B</rehearsal>", "")),
        (
            "metronome",
            direction(
                "<metronome><beat-unit>quarter</beat-unit><per-minute>80</per-minute></metronome>",
                "",
            ),
        ),
        (
            "octave shift",
            direction("<octave-shift type=\"down\" size=\"8\"/>", ""),
        ),
        ("wedge", direction("<wedge type=\"crescendo\"/>", "")),
    ] {
        out.push((
            format!("direction {name} inside a bar"),
            score("Violin", "", &[mid(&d), four.clone()]),
        ));
    }
    out.push((
        "pedal start and stop".to_string(),
        score(
            "Piano",
            "",
            &[m(&[
                direction("<pedal type=\"start\"/>", ""),
                q(""),
                q(""),
                direction("<pedal type=\"change\"/>", ""),
                q(""),
                direction("<pedal type=\"stop\"/>", ""),
                q(""),
            ])],
        ),
    ));
    out.push((
        "wedge over a bar line".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    q(""),
                    q(""),
                    direction("<wedge type=\"crescendo\"/>", ""),
                    q(""),
                    q(""),
                ]),
                m(&[
                    q(""),
                    direction("<wedge type=\"stop\"/>", ""),
                    q(""),
                    q(""),
                    q(""),
                ]),
            ],
        ),
    ));
    out.push((
        "three segno signs".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[direction("<segno/>", ""), four.clone()]),
                m(&[direction("<segno/>", ""), four.clone()]),
                m(&[direction("<segno/>", ""), four.clone()]),
            ],
        ),
    ));
    // bar lines and repeats
    for style in [
        "light-heavy",
        "light-light",
        "heavy-light",
        "heavy-heavy",
        "dashed",
        "dotted",
        "heavy",
        "tick",
        "short",
        "none",
        "regular",
    ] {
        out.push((
            format!("bar line {style}"),
            score(
                "Violin",
                "",
                &[
                    format!(
                        "{four}<barline location=\"right\"><bar-style>{style}</bar-style></barline>"
                    ),
                    four.clone(),
                ],
            ),
        ));
    }
    let fwd = "<barline location=\"left\"><repeat direction=\"forward\"/></barline>";
    let bwd = |times: &str| {
        format!(
            "<barline location=\"right\"><bar-style>light-heavy</bar-style>\
             <repeat direction=\"backward\"{times}/></barline>"
        )
    };
    let ending = |loc: &str, num: &str, ty: &str| {
        format!("<barline location=\"{loc}\"><ending number=\"{num}\" type=\"{ty}\"/></barline>")
    };
    out.push((
        "repeat".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                format!("{fwd}{four}{}", bwd("")),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "repeat three times".to_string(),
        score(
            "Violin",
            "",
            &[format!("{four}{}", bwd(" times=\"3\"")), four.clone()],
        ),
    ));
    out.push((
        "repeat with endings".to_string(),
        score(
            "Violin",
            "",
            &[
                format!("{fwd}{four}"),
                format!("{}{four}{}", ending("left", "1", "start"), bwd("")),
                format!(
                    "{}{four}{}",
                    ending("left", "2", "start"),
                    ending("right", "2", "discontinue")
                ),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "repeat with a single ending".to_string(),
        score(
            "Violin",
            "",
            &[
                format!("{fwd}{four}"),
                format!("{}{four}{}", ending("left", "1", "start"), bwd("")),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "repeat a thousand times".to_string(),
        score(
            "Violin",
            "",
            &[
                format!("{fwd}{four}{}", bwd(" times=\"1000\"")),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "repeat with endings ending the piece on a final bar line".to_string(),
        score(
            "Violin",
            "",
            &[
                format!("{fwd}{four}"),
                format!("{}{four}{}", ending("left", "1", "start"), bwd("")),
                format!(
                    "{}{four}{}<barline location=\"right\"><bar-style>light-heavy</bar-style>\
                     </barline>",
                    ending("left", "2", "start"),
                    ending("right", "2", "discontinue")
                ),
            ],
        ),
    ));
    out.push((
        "repeat at the end".to_string(),
        score("Violin", "", &[four.clone(), format!("{four}{}", bwd(""))]),
    ));
    // lyrics
    let lyric = |n: &str, syl: &str, text: &str, extra: &str| {
        format!(
            "<lyric number=\"{n}\"><syllabic>{syl}</syllabic><text>{text}</text>{extra}</lyric>"
        )
    };
    let sung = |p: &str, lyr: &str, notations: &str| {
        let n = if notations.is_empty() {
            String::new()
        } else {
            format!("<notations>{notations}</notations>")
        };
        format!(
            "<note>{}<duration>{DIV}</duration><voice>1</voice><type>quarter</type>{n}{lyr}</note>",
            pitch(p)
        )
    };
    out.push((
        "lyrics".to_string(),
        score(
            "Voice",
            "",
            &[m(&[
                sung("C5", &lyric("1", "begin", "Hal", ""), ""),
                sung("D5", &lyric("1", "end", "lo", ""), ""),
                sung("E5", &lyric("1", "single", "world", "<extend/>"), ""),
                sung("F5", "", ""),
            ])],
        ),
    ));
    out.push((
        "lyrics in two verses".to_string(),
        score(
            "Voice",
            "",
            &[m(&[
                sung(
                    "C5",
                    &format!(
                        "{}{}",
                        lyric("1", "single", "one", ""),
                        lyric("2", "single", "two", "")
                    ),
                    "",
                ),
                sung("D5", &lyric("1", "single", "a", ""), ""),
                sung("E5", &lyric("2", "single", "b", ""), ""),
                sung("F5", "", ""),
            ])],
        ),
    ));
    out.push((
        "lyrics under a slur".to_string(),
        score(
            "Voice",
            "",
            &[m(&[
                sung(
                    "C5",
                    &lyric("1", "single", "la", ""),
                    "<slur type=\"start\"/>",
                ),
                sung(
                    "D5",
                    &lyric("1", "single", "la", ""),
                    "<slur type=\"stop\"/>",
                ),
                sung("E5", &lyric("1", "single", "la", ""), ""),
                sung("F5", &lyric("1", "single", "la", ""), ""),
            ])],
        ),
    ));
    out.push((
        "lyrics with an elision".to_string(),
        score(
            "Voice",
            "",
            &[m(&[
                sung(
                    "C5",
                    "<lyric number=\"1\"><syllabic>single</syllabic><text>che</text><elision/>\
                     <syllabic>single</syllabic><text>a</text></lyric>",
                    "",
                ),
                sung("D5", &lyric("1", "single", "x2", ""), ""),
                sung("E5", &lyric("1", "single", "don't", ""), ""),
                sung("F5", &lyric("1", "single", "end.", ""), ""),
            ])],
        ),
    ));
    out.push((
        "lyrics humming".to_string(),
        score(
            "Voice",
            "",
            &[m(&[
                sung("C5", "<lyric number=\"1\"><humming/></lyric>", ""),
                sung("D5", &lyric("1", "single", "ah", ""), ""),
                q(""),
                q(""),
            ])],
        ),
    ));
    // chord symbols
    out.push((
        "chord symbols".to_string(),
        score(
            "Guitar",
            "",
            &[m(&[
                "<harmony><root><root-step>C</root-step></root><kind>major</kind></harmony>"
                    .to_string(),
                q(""),
                q(""),
                "<harmony><root><root-step>A</root-step></root><kind>minor-seventh</kind>\
                 <bass><bass-step>G</bass-step></bass></harmony>"
                    .to_string(),
                q(""),
                q(""),
            ])],
        ),
    ));
    out.push((
        "figured bass".to_string(),
        score(
            "Continuo",
            "",
            &[m(&[
                "<figured-bass><figure><figure-number>6</figure-number></figure></figured-bass>"
                    .to_string(),
                four.clone(),
            ])],
        ),
    ));
    // staves and voices
    let piano = |measures: &[String]| -> Vec<u8> {
        score(
            "Piano",
            "<staves>2</staves><clef number=\"2\"><sign>F</sign><line>4</line></clef>",
            measures,
        )
    };
    let lower = || {
        m(&[
            backup(4 * DIV),
            staff_note("C3", "half", 5, 2),
            staff_note("G3", "half", 5, 2),
        ])
    };
    out.push((
        "piano".to_string(),
        piano(&[m(&[
            staff_note("C5", "half", 1, 1),
            staff_note("E5", "half", 1, 1),
            lower(),
        ])]),
    ));
    out.push((
        "piano two voices".to_string(),
        piano(&[m(&[
            staff_note("C5", "half", 1, 1),
            staff_note("E5", "half", 1, 1),
            backup(4 * DIV),
            staff_note("G4", "whole", 2, 1),
            lower(),
        ])]),
    ));
    out.push((
        "piano four voices on a staff".to_string(),
        piano(&[m(&[
            staff_note("C6", "whole", 1, 1),
            backup(4 * DIV),
            staff_note("G5", "whole", 2, 1),
            backup(4 * DIV),
            staff_note("E5", "whole", 3, 1),
            backup(4 * DIV),
            staff_note("C5", "whole", 4, 1),
            lower(),
        ])]),
    ));
    out.push((
        "piano clef change under two voices".to_string(),
        piano(&[m(&[
            staff_note("C5", "half", 1, 1),
            "<attributes><clef number=\"1\"><sign>F</sign><line>4</line></clef></attributes>"
                .to_string(),
            staff_note("C4", "half", 1, 1),
            backup(4 * DIV),
            staff_note("G4", "whole", 2, 1),
            lower(),
        ])]),
    ));
    out.push((
        "piano pedal release with none down on the lower staff".to_string(),
        piano(&[m(&[
            staff_note("C5", "half", 1, 1),
            staff_note("E5", "half", 1, 1),
            backup(4 * DIV),
            "<direction><direction-type><pedal type=\"stop\"/></direction-type><staff>2</staff>\
             </direction>"
                .to_string(),
            staff_note("C3", "half", 5, 2),
            "<direction><direction-type><pedal type=\"start\"/></direction-type><staff>2\
             </staff></direction>"
                .to_string(),
            staff_note("G3", "half", 5, 2),
        ])]),
    ));
    out.push((
        "piano voice crossing staves".to_string(),
        piano(&[m(&[
            staff_note("C5", "quarter", 1, 1),
            staff_note("C4", "quarter", 1, 2),
            staff_note("E5", "half", 1, 1),
            lower(),
        ])]),
    ));
    out.push((
        "transposing clarinet".to_string(),
        score(
            "Clarinet in Bb",
            "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose>",
            std::slice::from_ref(&four),
        ),
    ));
    out.push((
        "octave-down guitar".to_string(),
        score(
            "Guitar",
            "<transpose><diatonic>-7</diatonic><chromatic>-12</chromatic></transpose>",
            std::slice::from_ref(&four),
        ),
    ));
    // drums
    let kit = [36, 38, 42];
    out.push((
        "drums one voice".to_string(),
        drum_score(
            &kit,
            &[m(&[
                drum_note(36, "quarter", 1),
                drum_note(38, "quarter", 1),
                drum_note(42, "quarter", 1),
                drum_note(38, "quarter", 1),
            ])],
        ),
    ));
    out.push((
        "drums two voices".to_string(),
        drum_score(
            &kit,
            &[
                m(&[
                    drum_note(42, "quarter", 1),
                    drum_note(42, "quarter", 1),
                    drum_note(42, "quarter", 1),
                    drum_note(42, "quarter", 1),
                    backup(4 * DIV),
                    drum_note(36, "half", 2),
                    drum_note(38, "half", 2),
                ]),
                m(&[
                    drum_note(42, "half", 1),
                    drum_note(42, "half", 1),
                    backup(4 * DIV),
                    drum_note(36, "whole", 2),
                ]),
                m(&[drum_note(42, "whole", 1)]),
            ],
        ),
    ));
    out.push((
        "drums two voices with a pickup, a time change and a tempo".to_string(),
        drum_score(
            &kit,
            &[
                m(&[
                    "<attributes><time><beats>4</beats><beat-type>4</beat-type></time>\
                     </attributes>"
                        .to_string(),
                    direction(
                        "<metronome><beat-unit>quarter</beat-unit><per-minute>100</per-minute>\
                         </metronome>",
                        "",
                    ),
                    drum_note(42, "quarter", 1),
                    backup(DIV),
                    drum_note(36, "quarter", 2),
                ]),
                m(&[
                    "<attributes><time><beats>3</beats><beat-type>4</beat-type></time>\
                     </attributes>"
                        .to_string(),
                    drum_note(42, "half", 1),
                    drum_note(42, "quarter", 1),
                    backup(3 * DIV),
                    drum_note(36, "quarter", 2),
                    drum_note(38, "half", 2),
                ]),
                m(&[drum_note(42, "half", 1), rest("quarter")]),
            ],
        ),
    ));
    out.push((
        "drums with an octave shift".to_string(),
        drum_score(
            &kit,
            &[m(&[
                direction("<octave-shift type=\"down\" size=\"8\"/>", ""),
                drum_note(36, "whole", 1),
            ])],
        ),
    ));
    out.push((
        "two parts in a bracket".to_string(),
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list>\
             <part-group type=\"start\" number=\"1\"><group-symbol>bracket</group-symbol>\
             </part-group><score-part id=\"P1\"><part-name>Violin</part-name></score-part>\
             <score-part id=\"P2\"><part-name>Viola</part-name></score-part>\
             <part-group type=\"stop\" number=\"1\"/></part-list>\
             <part id=\"P1\"><measure number=\"1\"><attributes><divisions>{DIV}</divisions>\
             <time><beats>4</beats><beat-type>4</beat-type></time></attributes>{four}</measure>\
             </part><part id=\"P2\"><measure number=\"1\"><attributes><divisions>{DIV}\
             </divisions><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>C\
             </sign><line>3</line></clef></attributes>{four}</measure></part></score-partwise>"
        )
        .into_bytes(),
    ));
    out
}

/// A note of voice `voice` on the part's only staff: `more` after `<type>` (ties go there
/// too), `notations` inside `<notations>`.
fn voice_note(p: &str, ty: &str, voice: u32, more: &str, notations: &str) -> String {
    let notations = if notations.is_empty() {
        String::new()
    } else {
        format!("<notations>{notations}</notations>")
    };
    format!(
        "<note>{}<duration>{}</duration><voice>{voice}</voice><type>{ty}</type>{more}\
         {notations}</note>",
        pitch(p),
        type_len(ty)
    )
}

/// A score of parts `(name, attributes, measures)`, divisions [`DIV`], 4/4, treble clef: the
/// attributes (a key, a transposition, a clef) in the first measure.
fn parts_score(parts: &[(&str, &str, Vec<String>)]) -> Vec<u8> {
    let mut list = String::new();
    let mut body = String::new();
    for (i, (name, attrs, measures)) in parts.iter().enumerate() {
        list.push_str(&format!(
            "<score-part id=\"P{i}\"><part-name>{name}</part-name></score-part>"
        ));
        body.push_str(&format!("<part id=\"P{i}\">"));
        for (j, m) in measures.iter().enumerate() {
            let clef = if attrs.contains("<clef") {
                ""
            } else {
                "<clef><sign>G</sign><line>2</line></clef>"
            };
            let head = if j == 0 {
                format!(
                    "<attributes><divisions>{DIV}</divisions>{attrs}<time><beats>4</beats>\
                     <beat-type>4</beat-type></time>{clef}</attributes>"
                )
            } else {
                String::new()
            };
            body.push_str(&format!(
                "<measure number=\"{}\">{head}{m}</measure>",
                j + 1
            ));
        }
        body.push_str("</part>");
    }
    format!(
        "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list>{list}</part-list>\
         {body}</score-partwise>"
    )
    .into_bytes()
}

/// A metronome mark of `bpm` quarters a minute that sounds.
fn metronome(bpm: u32) -> String {
    direction(
        &format!(
            "<metronome><beat-unit>quarter</beat-unit><per-minute>{bpm}</per-minute></metronome>"
        ),
        &format!("<sound tempo=\"{bpm}\"/>"),
    )
}

/// `items` at `quarters` into a bar whose notes fill it: back to that moment, on to the end.
fn at(quarters: u32, items: &str) -> String {
    let back = 4 * DIV - quarters * DIV;
    format!(
        "{}{items}<forward><duration>{back}</duration></forward>",
        backup(back)
    )
}

/// Forms the importer must write so that the gate accepts them: short last bars, crescendo
/// words, a sided post after a command word, pedals across staves, second marks, a tempo in a
/// two-voice drum bar, ties no note takes, grace notes beside a second voice, mid-bar key and
/// time changes, a longa tempo unit, a lyric tilde, staff keys; tempos inside another part's
/// held note, where no note starts or inside a tuplet that opens the bar, two tempos at one
/// moment; parts with other keys, enharmonic keys, no key; a 1024th inside a piece; codas inside
/// a bar, signs drawn twice or in a barline, the key the music is in, a timpani without a key,
/// ties between two spellings.
fn review_cases() -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let four = bar_of(&q(""));
    let three = format!("{}{}{}", q(""), q(""), q(""));
    let kit = [36, 38, 42];
    let words = |w: &str, placement: &str, extra: &str| {
        format!(
            "<direction placement=\"{placement}\"><direction-type><words>{w}</words>\
             </direction-type>{extra}</direction>"
        )
    };
    // the last bar shorter than its time
    out.push((
        "pickup and a short last bar".to_string(),
        score("Violin", "", &[q(""), four.clone(), three.clone()]),
    ));
    out.push((
        "short last bar without a pickup".to_string(),
        score("Violin", "", &[four.clone(), three.clone()]),
    ));
    out.push((
        "pickup and a short last bar ending a repeat".to_string(),
        score(
            "Violin",
            "",
            &[
                q(""),
                four.clone(),
                format!(
                    "{three}<barline location=\"right\"><bar-style>light-heavy</bar-style>\
                     <repeat direction=\"backward\"/></barline>"
                ),
            ],
        ),
    ));
    out.push((
        "drums two voices with a pickup and a short last bar".to_string(),
        drum_score(
            &kit,
            &[
                m(&[
                    drum_note(42, "quarter", 1),
                    backup(DIV),
                    drum_note(36, "quarter", 2),
                ]),
                m(&[
                    drum_note(42, "whole", 1),
                    backup(4 * DIV),
                    drum_note(36, "whole", 2),
                ]),
                m(&[
                    drum_note(42, "half", 1),
                    drum_note(42, "quarter", 1),
                    backup(3 * DIV),
                    drum_note(36, "half", 2),
                    drum_note(38, "quarter", 2),
                ]),
            ],
        ),
    ));
    // crescendo words
    out.push((
        "cresc. as words above and dim. below".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    words("cresc.", "above", ""),
                    q(""),
                    q(""),
                    q(""),
                    q("<dynamics><f/></dynamics>"),
                ]),
                m(&[
                    words("<![CDATA[dim.]]>", "below", ""),
                    q(""),
                    q(""),
                    q(""),
                    q("<dynamics><p/></dynamics>"),
                ]),
                four.clone(),
            ],
        ),
    ));
    for w in [
        "cresc",
        "Cresc.",
        "crescendo",
        "diminuendo",
        "decresc.",
        "CRESC.",
    ] {
        out.push((
            format!("words {w}"),
            score(
                "Violin",
                "",
                &[m(&[words(w, "below", ""), four.clone()]), four.clone()],
            ),
        ));
    }
    out.push((
        "cresc. words with dashes".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    "<direction placement=\"below\"><direction-type><words>cresc.</words>\
                     </direction-type><direction-type><dashes type=\"start\" number=\"1\"/>\
                     </direction-type></direction>"
                        .to_string(),
                    q(""),
                    q(""),
                    q(""),
                    q(""),
                ]),
                m(&[
                    q(""),
                    "<direction placement=\"below\"><direction-type><dashes type=\"stop\" \
                     number=\"1\"/></direction-type></direction>"
                        .to_string(),
                    q(""),
                    q(""),
                    q(""),
                ]),
            ],
        ),
    ));
    out.push((
        "cresc. as other dynamics".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    direction(
                        "<dynamics><other-dynamics>cresc.</other-dynamics></dynamics>",
                        "",
                    ),
                    four.clone(),
                ]),
                four.clone(),
            ],
        ),
    ));
    // a post with a side after a command word
    for (name, notations) in [
        (
            "trill and an inverted fermata",
            "<ornaments><trill-mark/></ornaments><fermata type=\"inverted\"/>",
        ),
        (
            "upbow and an inverted fermata",
            "<technical><up-bow/></technical><fermata type=\"inverted\"/>",
        ),
        (
            "two fermatas",
            "<fermata type=\"upright\"/><fermata type=\"inverted\"/>",
        ),
        (
            "two inverted fermatas",
            "<fermata type=\"inverted\"/><fermata type=\"inverted\">square</fermata>",
        ),
    ] {
        out.push((
            name.to_string(),
            score("Violin", "", &[bar_of(&q(notations))]),
        ));
    }
    out.push((
        "fermata and words below".to_string(),
        score(
            "Violin",
            "",
            &[m(&[words("lunga", "below", ""), bar_of(&q("<fermata/>"))])],
        ),
    ));
    // pedals across staves, sostenuto, second rehearsal mark
    let piano = |key: &str, measures: &[String]| -> Vec<u8> {
        score(
            "Piano",
            &format!(
                "{key}<staves>2</staves><clef number=\"2\"><sign>F</sign><line>4</line></clef>"
            ),
            measures,
        )
    };
    let pedal = |ty: &str, staff: u32| {
        direction(
            &format!("<pedal type=\"{ty}\"/>"),
            &format!("<staff>{staff}</staff>"),
        )
    };
    out.push((
        "pedal pressed on the upper staff, released on the lower".to_string(),
        piano(
            "",
            &[
                m(&[
                    pedal("start", 1),
                    staff_note("C5", "half", 1, 1),
                    staff_note("E5", "half", 1, 1),
                    backup(4 * DIV),
                    staff_note("C3", "half", 5, 2),
                    pedal("stop", 2),
                    staff_note("G3", "half", 5, 2),
                ]),
                m(&[
                    staff_note("C5", "whole", 1, 1),
                    backup(4 * DIV),
                    staff_note("C3", "whole", 5, 2),
                ]),
            ],
        ),
    ));
    out.push((
        "pedal released on the lower staff under a held note".to_string(),
        piano(
            "",
            &[
                m(&[
                    pedal("start", 1),
                    staff_note("C5", "whole", 1, 1),
                    backup(4 * DIV),
                    staff_note("C3", "half", 5, 2),
                    pedal("stop", 2),
                    staff_note("G3", "half", 5, 2),
                ]),
                m(&[
                    staff_note("C5", "whole", 1, 1),
                    backup(4 * DIV),
                    staff_note("C3", "whole", 5, 2),
                ]),
            ],
        ),
    ));
    out.push((
        "sostenuto pedal".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[direction("<pedal type=\"sostenuto\"/>", ""), four.clone()]),
                m(&[direction("<pedal type=\"stop\"/>", ""), four.clone()]),
            ],
        ),
    ));
    out.push((
        "two rehearsal marks in a bar".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    direction("<rehearsal>A</rehearsal>", ""),
                    q(""),
                    q(""),
                    direction("<rehearsal>B</rehearsal>", ""),
                    q(""),
                    q(""),
                ]),
                four.clone(),
            ],
        ),
    ));
    // a tempo inside a drum bar with two voices
    out.push((
        "drums two voices with a tempo inside the bar".to_string(),
        drum_score(
            &kit,
            &[
                m(&[
                    drum_note(42, "quarter", 1),
                    drum_note(42, "quarter", 1),
                    direction(
                        "<metronome><beat-unit>quarter</beat-unit><per-minute>60</per-minute>\
                         </metronome>",
                        "<sound tempo=\"60\"/>",
                    ),
                    drum_note(42, "quarter", 1),
                    drum_note(42, "quarter", 1),
                    backup(4 * DIV),
                    "<forward><duration>24</duration></forward>".to_string(),
                    drum_note(36, "half", 2),
                ]),
                m(&[drum_note(42, "whole", 1)]),
            ],
        ),
    ));
    // ties no note takes
    let tie = "<tie type=\"start\"/>";
    out.push((
        "let-ring tie before the same pitch".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                note("G4", "quarter", "", ""),
                note("C5", "quarter", "", "<tied type=\"let-ring\"/>"),
                note("C5", "quarter", "", ""),
                note("E5", "quarter", "", ""),
            ])],
        ),
    ));
    out.push((
        "let-ring tie on the last note".to_string(),
        score(
            "Violin",
            "",
            &[m(&[q(""), q(""), q(""), q("<tied type=\"let-ring\"/>")])],
        ),
    ));
    out.push((
        "tie to another pitch".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                note("C5", "quarter", tie, "<tied type=\"start\"/>"),
                note("D5", "quarter", "", ""),
                q(""),
                note("C5", "quarter", tie, "<tied type=\"start\"/>"),
            ])],
        ),
    ));
    // grace notes beside a second voice, a grace tied to its main note
    let grace = |p: &str, voice: u32, more: &str| {
        format!(
            "<note><grace/>{}<voice>{voice}</voice><type>eighth</type>{more}</note>",
            pitch(p)
        )
    };
    out.push((
        "grace note at the start beside a second voice".to_string(),
        score(
            "Flute",
            "",
            &[
                m(&[
                    grace("D5", 1, ""),
                    voice_note("C5", "quarter", 1, "", ""),
                    voice_note("C5", "quarter", 1, "", ""),
                    voice_note("C5", "half", 1, "", ""),
                    backup(4 * DIV),
                    voice_note("A4", "whole", 2, "", ""),
                ]),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "grace note at a key change beside a second voice".to_string(),
        score(
            "Flute",
            "",
            &[
                m(&[
                    voice_note("C5", "whole", 1, "", ""),
                    backup(4 * DIV),
                    voice_note("A4", "whole", 2, "", ""),
                ]),
                m(&[
                    "<attributes><key><fifths>2</fifths></key></attributes>".to_string(),
                    grace("E5", 1, ""),
                    voice_note("D5", "whole", 1, "", ""),
                    backup(4 * DIV),
                    voice_note("A4", "whole", 2, "", ""),
                ]),
            ],
        ),
    ));
    out.push((
        "grace note tied to its main note".to_string(),
        score(
            "Violin",
            "",
            &[m(&[
                grace(
                    "C5",
                    1,
                    "<tie type=\"start\"/><notations><tied type=\"start\"/></notations>",
                ),
                four.clone(),
            ])],
        ),
    ));
    // key and time changes inside a bar
    out.push((
        "key change inside a bar".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    q(""),
                    q(""),
                    "<attributes><key><fifths>2</fifths></key></attributes>".to_string(),
                    q(""),
                    q(""),
                ]),
                four.clone(),
            ],
        ),
    ));
    out.push((
        "time change inside a bar".to_string(),
        score(
            "Violin",
            "",
            &[
                m(&[
                    q(""),
                    q(""),
                    "<attributes><time><beats>3</beats><beat-type>4</beat-type></time></attributes>"
                        .to_string(),
                    q(""),
                    q(""),
                ]),
                three.clone(),
                three.clone(),
            ],
        ),
    ));
    // a longa tempo unit, a lyric tilde, different keys on a part's staves
    for unit in ["long", "maxima"] {
        out.push((
            format!("tempo on a {unit}"),
            score(
                "Violin",
                "",
                &[m(&[
                    direction(
                        &format!("<metronome><beat-unit>{unit}</beat-unit><per-minute>10</per-minute></metronome>"),
                        "",
                    ),
                    four.clone(),
                ])],
            ),
        ));
    }
    let sung = |text: &str| {
        format!(
            "<note>{}<duration>{DIV}</duration><voice>1</voice><type>quarter</type>\
             <lyric number=\"1\"><syllabic>single</syllabic><text>{text}</text></lyric></note>",
            pitch("C5")
        )
    };
    out.push((
        "lyric syllables of tildes".to_string(),
        score(
            "Voice",
            "",
            &[m(&[sung("a"), sung("~"), sung("~~"), sung("b~")])],
        ),
    ));
    out.push((
        "piano staves with different keys".to_string(),
        piano(
            "<key number=\"1\"><fifths>2</fifths></key><key number=\"2\"><fifths>0</fifths></key>",
            &[m(&[
                staff_note("D5", "whole", 1, 1),
                backup(4 * DIV),
                staff_note("C3", "whole", 5, 2),
            ])],
        ),
    ));
    // tempos where the first stream holds a note
    let whole = || note("C5", "whole", "", "");
    let quarters_with = |tempo: &str| format!("{}{}{tempo}{}{}", q(""), q(""), q(""), q(""));
    out.push((
        "tempo of the second part inside the first part's held note".to_string(),
        parts_score(&[
            ("Flute", "", vec![whole()]),
            ("Oboe", "", vec![quarters_with(&metronome(90))]),
        ]),
    ));
    out.push((
        "tempo of the second part inside a held note, then a bar".to_string(),
        parts_score(&[
            ("Flute", "", vec![whole(), whole()]),
            ("Oboe", "", vec![quarters_with(&metronome(90)), whole()]),
        ]),
    ));
    out.push((
        "tempo of the drums inside the first part's held note".to_string(),
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Flute</part-name></score-part><score-part id=\"P2\">\
             <part-name>Drums</part-name>{}</score-part></part-list><part id=\"P1\"><measure \
             number=\"1\"><attributes><divisions>{DIV}</divisions><time><beats>4</beats>\
             <beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>\
             </attributes>{}</measure></part><part id=\"P2\"><measure number=\"1\"><attributes>\
             <divisions>{DIV}</divisions><time><beats>4</beats><beat-type>4</beat-type></time>\
             <clef><sign>percussion</sign></clef></attributes>{}</measure></part>\
             </score-partwise>",
            [36, 42]
                .iter()
                .map(|k| format!(
                    "<score-instrument id=\"I{k}\"><instrument-name>k{k}</instrument-name>\
                     </score-instrument><midi-instrument id=\"I{k}\"><midi-channel>10\
                     </midi-channel><midi-unpitched>{}</midi-unpitched></midi-instrument>",
                    k + 1
                ))
                .collect::<String>(),
            whole(),
            m(&[
                drum_note(42, "quarter", 1),
                drum_note(42, "quarter", 1),
                metronome(90),
                drum_note(42, "quarter", 1),
                drum_note(42, "quarter", 1),
                backup(4 * DIV),
                "<forward><duration>24</duration></forward>".to_string(),
                drum_note(36, "half", 2),
            ]),
        )
        .into_bytes(),
    ));
    out.push((
        "tempo where no note starts".to_string(),
        parts_score(&[
            ("Flute", "", vec![whole(), whole()]),
            (
                "Oboe",
                "",
                vec![format!("{}{}", whole(), at(1, &metronome(90))), whole()],
            ),
        ]),
    ));
    out.push((
        "tempo where no note starts, the bar line before holding one".to_string(),
        parts_score(&[
            (
                "Flute",
                "",
                vec![format!("{}{}", metronome(60), whole()), whole()],
            ),
            (
                "Oboe",
                "",
                vec![format!("{}{}", whole(), at(1, &metronome(90))), whole()],
            ),
        ]),
    ));
    out.push((
        "tempo inside the last held note".to_string(),
        parts_score(&[(
            "Flute",
            "",
            vec![format!("{}{}", whole(), at(2, &metronome(90)))],
        )]),
    ));
    let triplet = note(
        "C5",
        "eighth",
        "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes>\
         </time-modification>",
        "",
    )
    .replace(
        &format!("<duration>{}</duration>", DIV / 2),
        &format!("<duration>{}</duration>", DIV / 3),
    );
    out.push((
        "tempo inside a tuplet that opens the bar".to_string(),
        parts_score(&[(
            "Flute",
            "",
            vec![format!(
                "{triplet}{}{triplet}{triplet}{}",
                metronome(90),
                note("C5", "half", "<dot/>", "")
            )],
        )]),
    ));
    out.push((
        "two tempos of other speeds at one moment".to_string(),
        parts_score(&[
            (
                "Flute",
                "",
                vec![quarters_with("").replacen("<note>", &format!("{}<note>", metronome(60)), 1)],
            ),
            (
                "Oboe",
                "",
                vec![quarters_with("").replacen("<note>", &format!("{}<note>", metronome(90)), 1)],
            ),
        ]),
    ));
    out.push((
        "a sound tempo, then a text and a metronome mark of its speed".to_string(),
        parts_score(&[
            (
                "Flute",
                "",
                vec![format!("<sound tempo=\"120\"/>{}", bar_of(&q("")))],
            ),
            (
                "Oboe",
                "",
                vec![format!(
                    "{}{}",
                    direction(
                        "<words>Allegro</words></direction-type><direction-type><metronome>\
                         <beat-unit>quarter</beat-unit><beat-unit-dot/><per-minute>80\
                         </per-minute></metronome>",
                        ""
                    ),
                    bar_of(&q(""))
                )],
            ),
        ]),
    ));
    let tempo_at = |where_: &str| {
        format!(
            "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter\
             </beat-unit><per-minute>90</per-minute></metronome></direction-type>{where_}\
             </direction>"
        )
    };
    out.push((
        "tempo in the second voice of a staff".to_string(),
        parts_score(&[(
            "Flute",
            "",
            vec![m(&[
                voice_note("C5", "whole", 1, "", ""),
                backup(4 * DIV),
                voice_note("A4", "half", 2, "", ""),
                tempo_at("<voice>2</voice>"),
                voice_note("A4", "quarter", 2, "", ""),
                voice_note("A4", "quarter", 2, "", ""),
            ])],
        )]),
    ));
    out.push((
        "tempo in a piano's lower staff".to_string(),
        parts_score(&[(
            "Piano",
            "<staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef>\
             <clef number=\"2\"><sign>F</sign><line>4</line></clef>",
            vec![m(&[
                staff_note("C5", "whole", 1, 1),
                backup(4 * DIV),
                staff_note("C3", "half", 5, 2),
                tempo_at("<staff>2</staff>"),
                staff_note("G3", "quarter", 5, 2),
                staff_note("C3", "quarter", 5, 2),
            ])],
        )]),
    ));
    // keys across parts
    out.push((
        "horn in F without a key signature before a piano in D major".to_string(),
        parts_score(&[
            (
                "Horn in F",
                "<key><fifths>0</fifths></key><transpose><diatonic>-4</diatonic>\
                 <chromatic>-7</chromatic></transpose>",
                vec![bar_of(&q(""))],
            ),
            (
                "Piano",
                "<key><fifths>2</fifths></key>",
                vec![bar_of(&q(""))],
            ),
        ]),
    ));
    let key = |fifths: i32| format!("<key><fifths>{fifths}</fifths></key>");
    out.push((
        "two parts with keys of two and no sharps".to_string(),
        parts_score(&[
            ("Violin", &key(2), vec![bar_of(&q(""))]),
            ("Viola", &key(0), vec![bar_of(&q(""))]),
        ]),
    ));
    out.push((
        "horn in F without a key signature, a part without a key".to_string(),
        parts_score(&[
            ("Flute", &key(2), vec![bar_of(&q(""))]),
            (
                "Horn in F",
                "<key><fifths>0</fifths></key><transpose><diatonic>-4</diatonic>\
                 <chromatic>-7</chromatic></transpose>",
                vec![bar_of(&q(""))],
            ),
            ("Viola", "", vec![bar_of(&q(""))]),
        ]),
    ));
    out.push((
        "clarinet in Bb in Ab major beside F# major".to_string(),
        parts_score(&[
            ("Flute", &key(6), vec![bar_of(&q(""))]),
            (
                "Clarinet in Bb",
                "<key><fifths>-4</fifths></key><transpose><diatonic>-1</diatonic>\
                 <chromatic>-2</chromatic></transpose>",
                vec![format!(
                    "{}{}{}{}",
                    note("Ab4", "quarter", "", ""),
                    q(""),
                    note("Eb5", "quarter", "", ""),
                    note("Db5", "quarter", "", "")
                )],
            ),
        ]),
    ));
    out.push((
        "the same signature in another mode".to_string(),
        parts_score(&[
            (
                "Violin",
                "<key><fifths>2</fifths><mode>major</mode></key>",
                vec![bar_of(&q(""))],
            ),
            (
                "Viola",
                "<key><fifths>2</fifths><mode>minor</mode></key>",
                vec![bar_of(&q(""))],
            ),
        ]),
    ));
    let change = format!("<attributes>{}</attributes>{}", key(1), bar_of(&q("")));
    out.push((
        "a key change two of three parts write".to_string(),
        parts_score(&[
            ("Violin", &key(2), vec![bar_of(&q("")), change.clone()]),
            ("Viola", &key(2), vec![bar_of(&q("")), change]),
            ("Cello", &key(2), vec![bar_of(&q("")), bar_of(&q(""))]),
        ]),
    ));
    // a 1024th inside a piece (alone it leaves the import empty, ariolos-import tests/strict.rs)
    out.push((
        "a 1024th inside a piece".to_string(),
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Violin</part-name></score-part></part-list><part id=\"P1\">\
             <measure number=\"1\"><attributes><divisions>256</divisions><time><beats>4\
             </beats><beat-type>4</beat-type></time></attributes>{}{}{}<note><pitch><step>D\
             </step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>1024th\
             </type></note><note><rest/><duration>255</duration><voice>1</voice></note>\
             </measure></part></score-partwise>",
            q("").replace(&format!(">{DIV}<"), ">256<"),
            q("").replace(&format!(">{DIV}<"), ">256<"),
            q("").replace(&format!(">{DIV}<"), ">256<"),
        )
        .into_bytes(),
    ));
    // segno and coda signs stand between the bar references of the first assembly
    let four = bar_of(&q(""));
    let segno = || direction("<segno/>", "");
    let coda = || direction("<coda/>", "");
    let fwd = "<barline location=\"left\"><repeat direction=\"forward\"/></barline>";
    let ending = |loc: &str, num: &str, ty: &str| {
        format!("<barline location=\"{loc}\"><ending number=\"{num}\" type=\"{ty}\"/></barline>")
    };
    let last = "<barline location=\"right\"><bar-style>light-heavy</bar-style></barline>";
    out.push((
        "a segno and a coda at the first bars of a repeat and of an ending".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                format!("{fwd}{}{four}", segno()),
                format!(
                    "{}{four}<barline location=\"right\"><bar-style>light-heavy</bar-style>\
                     <ending number=\"1\" type=\"stop\"/><repeat direction=\"backward\"/>\
                     </barline>",
                    ending("left", "1", "start")
                ),
                format!(
                    "{}{}{four}{}",
                    ending("left", "2", "start"),
                    coda(),
                    ending("right", "2", "discontinue")
                ),
                format!("{}{four}{last}", coda()),
            ],
        ),
    ));
    out.push((
        "a coda after the last note, before a final bar line".to_string(),
        score(
            "Violin",
            "",
            &[four.clone(), format!("{four}{}{last}", coda())],
        ),
    ));
    out.push((
        "a segno and a coda where they mark nothing".to_string(),
        score(
            "Violin",
            "",
            &[format!("{}{four}", coda()), format!("{four}{}", segno())],
        ),
    ));
    out.push((
        "a segno and a coda only in the second part".to_string(),
        parts_score(&[
            ("Violin", "", vec![four.clone(), four.clone(), four.clone()]),
            (
                "Viola",
                "",
                vec![
                    four.clone(),
                    format!("{}{four}", segno()),
                    format!("{four}{}", coda()),
                ],
            ),
        ]),
    ));
    // a coda inside a bar ends that bar, also in the first and the last; a
    // direction drawing two signs; signs in a barline
    let mid = |sign: String| format!("{}{}{sign}{}{}", q(""), q(""), q(""), q(""));
    out.push((
        "codas inside the first and the last bar".to_string(),
        score("Violin", "", &[mid(coda()), four.clone(), mid(coda())]),
    ));
    out.push((
        "a coda and a segno drawn twice".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                format!("{four}{}", direction("<coda/><coda/>", "")),
                format!("{}{four}", direction("<segno/><segno/>", "")),
            ],
        ),
    ));
    out.push((
        "a segno and a coda in barlines".to_string(),
        score(
            "Violin",
            "",
            &[
                four.clone(),
                format!(
                    "<barline location=\"left\"><segno/></barline>{four}\
                     <barline location=\"right\"><coda/></barline>"
                ),
                four.clone(),
            ],
        ),
    ));
    // keys: the key the music is in (horns without a signature, parts resting in another
    // key), a timpani part without a key signature
    let horn = "<key><fifths>0</fifths></key><transpose><diatonic>-4</diatonic>\
                <chromatic>-7</chromatic></transpose>";
    let d_major = format!(
        "{}{}{}{}",
        note("D5", "quarter", "", ""),
        note("F#5", "quarter", "", ""),
        note("A5", "quarter", "", ""),
        note("D5", "quarter", "", "")
    );
    let horn_notes = (0..4)
        .map(|_| note("E5", "quarter", "", ""))
        .collect::<String>();
    out.push((
        "two horns without a signature beside a violin in D".to_string(),
        parts_score(&[
            ("Horn in F", horn, vec![horn_notes.clone()]),
            ("Horn in F", horn, vec![horn_notes]),
            (
                "Violin",
                "<key><fifths>2</fifths></key>",
                vec![d_major.clone()],
            ),
            (
                "Timpani",
                "<key><fifths>0</fifths></key>",
                vec![four.clone()],
            ),
        ]),
    ));
    let rests = format!("{}{}", rest("half"), rest("half"));
    out.push((
        "parts resting in C beside a violin in E".to_string(),
        parts_score(&[
            (
                "Flute",
                "<key><fifths>0</fifths></key>",
                vec![rests.clone()],
            ),
            ("Oboe", "<key><fifths>0</fifths></key>", vec![rests]),
            (
                "Violin",
                "<key><fifths>4</fifths></key>",
                vec![format!(
                    "{}{}{}{}",
                    note("E5", "quarter", "", ""),
                    note("G#5", "quarter", "", ""),
                    note("B5", "quarter", "", ""),
                    note("E5", "quarter", "", "")
                )],
            ),
        ]),
    ));
    out.push((
        "a timpani without a key beside a violin in D".to_string(),
        parts_score(&[
            ("Violin", "<key><fifths>2</fifths></key>", vec![d_major]),
            ("Timpani", "", vec![four.clone()]),
        ]),
    ));
    // ties between two spellings: F# tied over a change to G-flat major, and a part respelled
    // into the score's key in one bar, not in the next
    let tied = |p: &str, ty: &str| {
        note(
            p,
            "quarter",
            &format!("<tie type=\"{ty}\"/>"),
            &format!("<tied type=\"{ty}\"/>"),
        )
    };
    out.push((
        "F# tied to Gb over an enharmonic key change".to_string(),
        score(
            "Flute",
            "<key><fifths>6</fifths></key>",
            &[
                format!("{}{}{}{}", q(""), q(""), q(""), tied("F#5", "start")),
                format!(
                    "<attributes><key><fifths>-6</fifths></key></attributes>{}{}{}{}",
                    tied("Gb5", "stop"),
                    note("Bb4", "quarter", "", ""),
                    note("Db5", "quarter", "", ""),
                    note("Gb4", "quarter", "", "")
                ),
            ],
        ),
    ));
    let to_d = "<attributes><key><fifths>2</fifths></key></attributes>";
    let fs_bar = format!(
        "{}{}{}{}",
        note("F#4", "quarter", "", ""),
        note("A#4", "quarter", "", ""),
        note("C#5", "quarter", "", ""),
        note("B4", "quarter", "", "")
    );
    let d_bar = format!(
        "{to_d}{}{}{}{}",
        note("D5", "quarter", "", ""),
        note("F#5", "quarter", "", ""),
        note("A5", "quarter", "", ""),
        note("D5", "quarter", "", "")
    );
    out.push((
        "a respelled part tied across its key change".to_string(),
        parts_score(&[
            (
                "Flute",
                "<key><fifths>6</fifths></key>",
                vec![fs_bar.clone(), d_bar.clone()],
            ),
            ("Oboe", "<key><fifths>6</fifths></key>", vec![fs_bar, d_bar]),
            (
                "Violin",
                "<key><fifths>-6</fifths></key>",
                vec![
                    format!(
                        "{}{}{}{}",
                        note("Gb4", "quarter", "", ""),
                        note("Bb4", "quarter", "", ""),
                        note("Db5", "quarter", "", ""),
                        tied("Gb5", "start")
                    ),
                    format!(
                        "{to_d}{}{}{}{}",
                        tied("Gb5", "stop"),
                        note("D5", "quarter", "", ""),
                        note("F#5", "quarter", "", ""),
                        note("A5", "quarter", "", "")
                    ),
                ],
            ),
        ]),
    ));
    out
}

#[test]
fn every_construct_the_importer_writes_passes_the_gate() {
    let cases: Vec<(String, Result<String, String>)> = construct_cases()
        .into_iter()
        .chain(structure_cases())
        .chain(review_cases())
        .map(|(name, xml)| (name, import(&xml, &Options::default())))
        .collect();
    check_all(&cases);
}

#[test]
fn every_catalogue_instrument_passes_the_gate() {
    let mut cases = Vec::new();
    for name in catalogue::names() {
        let xml = score("Part", "", &[bar_of(&q(""))]);
        let opts = Options {
            instruments: BTreeMap::from([("P1".to_string(), name.to_string())]),
            ..Options::default()
        };
        cases.push((format!("instrument {name}"), import(&xml, &opts)));
    }
    for (key, _) in catalogue::GM_DRUMS {
        let xml = drum_score(
            &[*key],
            &[m(&[
                drum_note(*key, "quarter", 1),
                drum_note(*key, "quarter", 1),
                drum_note(*key, "half", 1),
            ])],
        );
        cases.push((format!("drum {key}"), import(&xml, &Options::default())));
    }
    check_all(&cases);
}

/// Every name the importer writes must be accepted and drawn.
#[test]
fn the_importers_names_are_the_gates() {
    let mut wrong = Vec::new();
    for name in written::script_names() {
        if !ariolos_engrave::script_names().contains(&name) {
            wrong.push(format!("script {name}"));
        }
    }
    for name in written::dynamic_names() {
        // the glyph-only dynamics have no LilyPond command
        let drawn = ariolos_engrave::dynamic_names().contains(&name)
            && !strict::GLYPH_ONLY_DYNAMICS.contains(&name);
        if !drawn {
            wrong.push(format!("dynamic {name}"));
        }
    }
    for &name in written::clef_names() {
        // strict notation writes one spelling of each clef
        let drawn = ariolos_engrave::clef_names().contains(&name)
            && !strict::CLEF_SPELLINGS.contains(&name);
        if !drawn {
            wrong.push(format!("clef {name}"));
        }
    }
    for &name in written::commands() {
        let listed =
            strict::V1_POST_COMMANDS.contains(&name) || strict::BAR_COMMANDS.contains(&name);
        if !listed {
            wrong.push(format!("command {name}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    // the bar lines: each passes the gate in a strict piece
    for &bar in written::bar_lines() {
        let text = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"B\" tagline = ##f }}\n\
             v.1 = {{ c''1 }}\nv.2 = {{ c''1 }}\n\
             v = {{ \\clef treble \\key c \\major \\time 4/4 \\v.1 | \\bar \"{bar}\" \\v.2 | }}\n\
             \\score {{ \\new Staff \\with {{ midiInstrument = \"violin\" }} \\v \\layout {{}} \\midi {{}} }}\n"
        );
        let verdict = strict::check_source(&text).expect("a strict piece");
        assert!(verdict.errors.is_empty(), "{bar}: {:?}", verdict.errors);
    }
}
