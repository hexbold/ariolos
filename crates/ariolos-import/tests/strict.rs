//! What the importer writes where strict notation (`docs/notation.md`) refuses LilyPond's
//! other spellings: each test imports a small MusicXML
//! file and reads the bars and the report. The strict gate itself checks every construct in
//! `crates/ariolos-lyimport/tests/musicxml.rs`.

mod common;

use ariolos_import::{written, ImportResult};

use common::*;

/// Divisions per quarter of [`score`].
const DIV: u32 = 4;

/// A one-part score (`P1`, `name`): `attrs` in the first measure's `<attributes>` after the
/// divisions (4/4, treble clef and C major unless `attrs` states them).
fn score(name: &str, attrs: &str, measures: &[&str]) -> ImportResult {
    let mut head = format!("<divisions>{DIV}</divisions>");
    if !attrs.contains("<key") {
        head.push_str("<key><fifths>0</fifths></key>");
    }
    if !attrs.contains("<time") {
        head.push_str("<time><beats>4</beats><beat-type>4</beat-type></time>");
    }
    if !attrs.contains("<clef") {
        head.push_str("<clef><sign>G</sign><line>2</line></clef>");
    }
    let mut body = String::new();
    for (i, m) in measures.iter().enumerate() {
        let a = if i == 0 {
            format!("<attributes>{head}{attrs}</attributes>")
        } else {
            String::new()
        };
        body.push_str(&format!("<measure number=\"{}\">{a}{m}</measure>", i + 1));
    }
    read(
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>{name}</part-name></score-part></part-list><part id=\"P1\">\
             {body}</part></score-partwise>"
        )
        .as_bytes(),
    )
}

/// A note at `p` (`C5`, `F#4`, `Bb3`), `dur` divisions, `more` after `<voice>` (type, dots,
/// beams), `notations` inside `<notations>`.
fn note(p: &str, dur: u32, more: &str, notations: &str) -> String {
    let (alter, octave) = match &p[1..2] {
        "#" => (1, &p[2..]),
        "b" => (-1, &p[2..]),
        _ => (0, &p[1..]),
    };
    let notations = if notations.is_empty() {
        String::new()
    } else {
        format!("<notations>{notations}</notations>")
    };
    format!(
        "<note><pitch><step>{}</step><alter>{alter}</alter><octave>{octave}</octave></pitch>\
         <duration>{dur}</duration><voice>1</voice>{more}{notations}</note>",
        &p[..1]
    )
}

fn quarter(notations: &str) -> String {
    note("C5", DIV, "<type>quarter</type>", notations)
}

fn eighth(p: &str, beam: &str) -> String {
    let beam = if beam.is_empty() {
        String::new()
    } else {
        format!("<beam number=\"1\">{beam}</beam>")
    };
    note(p, DIV / 2, &format!("<type>eighth</type>{beam}"), "")
}

fn rest(dur: u32, ty: &str) -> String {
    format!("<note><rest/><duration>{dur}</duration><voice>1</voice><type>{ty}</type></note>")
}

fn direction(kind: &str) -> String {
    format!("<direction placement=\"above\"><direction-type>{kind}</direction-type></direction>")
}

/// Four quarters, the first with `notations`.
fn four(notations: &str) -> String {
    format!(
        "{}{}{}{}",
        quarter(notations),
        quarter(""),
        quarter(""),
        quarter("")
    )
}

/// The line of bar variable `var` (`name.label = { ... }`), its alignment spaces squashed.
fn bar(res: &ImportResult, var: &str) -> String {
    bar_line(&res.text, var)
}

fn bar_line(text: &str, var: &str) -> String {
    let line = text
        .lines()
        .find(|l| {
            l.strip_prefix(var)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
        .unwrap_or_else(|| panic!("no bar {var} in\n{text}"));
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The report entry of `code`: its count and details.
fn reported(res: &ImportResult, code: &str) -> Option<(usize, Vec<String>)> {
    res.report
        .iter()
        .find(|e| e.code == code)
        .map(|e| (e.count, e.details.clone()))
}

#[test]
fn a_beam_is_cut_at_a_rest_and_at_the_bar_line() {
    let res = score(
        "Violin",
        "",
        &[
            &format!(
                "{}{}{}{}{}{}",
                quarter(""),
                quarter(""),
                eighth("C5", "begin"),
                rest(DIV / 2, "eighth"),
                eighth("D5", "continue"),
                eighth("E5", "continue"),
            ),
            &format!(
                "{}{}{}{}{}",
                eighth("F5", "continue"),
                eighth("G5", "end"),
                quarter(""),
                quarter(""),
                quarter("")
            ),
        ],
    );
    // the beam over a rest and a bar line keeps its runs of two notes: [d e] and [f g]
    assert_eq!(
        bar(&res, "violin.1"),
        "violin.1 = { \\clef treble \\key c \\major \\time 4/4 c''4 c''4 c''8 r8 d''8[ e''8] }"
    );
    assert_eq!(
        bar(&res, "violin.2"),
        "violin.2 = { f''8[ g''8] c''4 c''4 c''4 }"
    );
    assert_eq!(reported(&res, "beam_cut"), Some((1, vec![])));
    // a beam with no cut is written as the source has it, unreported
    let res = score(
        "Violin",
        "",
        &[&format!(
            "{}{}{}{}{}",
            eighth("C5", "begin"),
            eighth("D5", "end"),
            quarter(""),
            quarter(""),
            quarter("")
        )],
    );
    assert!(bar(&res, "violin.1").contains("c''8[ d''8] c''4"));
    assert_eq!(reported(&res, "beam_cut"), None);
}

#[test]
fn a_length_without_its_tuplet_is_written_in_one() {
    // with divisions 3 per quarter an eighth triplet note lasts one division
    let xml = |notes: &str| {
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Violin</part-name></score-part></part-list><part id=\"P1\">\
             <measure number=\"1\"><attributes><divisions>3</divisions><time><beats>4</beats>\
             <beat-type>4</beat-type></time></attributes>{notes}</measure></part>\
             </score-partwise>"
        )
    };
    let n = |dur: u32, ty: &str| {
        format!(
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>{dur}</duration>\
             <voice>1</voice>{ty}</note>"
        )
    };
    let typed = "<type>eighth</type>";
    let res = read(
        xml(&format!(
            "{}{}{}{}",
            n(1, typed),
            n(1, typed),
            n(1, typed),
            n(9, "")
        ))
        .as_bytes(),
    );
    // `c''8*2/3` is refused on a note: the triplet is written, the written value kept
    assert!(
        bar(&res, "violin.1").contains("\\tuplet 3/2 { c''8 c''8 c''8 } c''2."),
        "{}",
        res.text
    );
    assert!(!res.text.contains('*'), "{}", res.text);
    assert!(reported(&res, "duration_adjusted").is_some());
    // quarter triplets with no type at all, then a half rest
    let res = read(
        xml(&format!(
            "{}{}{}<note><rest/><duration>6</duration><voice>1</voice></note>",
            n(2, ""),
            n(2, ""),
            n(2, "")
        ))
        .as_bytes(),
    );
    assert!(
        bar(&res, "violin.1").contains("\\tuplet 3/2 { c''4 c''4 c''4 } r2"),
        "{}",
        res.text
    );
}

#[test]
fn a_length_no_tuplet_up_to_31_writes_is_a_spacer() {
    // 1/148 and 9/37 of a whole note (divisions 37), then three quarters
    let n = |dur: u32| {
        format!(
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>{dur}</duration>\
             <voice>1</voice></note>"
        )
    };
    let res = read(
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Violin</part-name></score-part></part-list><part id=\"P1\">\
             <measure number=\"1\"><attributes><divisions>37</divisions><time><beats>4</beats>\
             <beat-type>4</beat-type></time></attributes>{}{}{}{}{}</measure></part>\
             </score-partwise>",
            n(1),
            n(36),
            n(37),
            n(37),
            n(37)
        )
        .as_bytes(),
    );
    assert!(
        bar(&res, "violin.1").contains("s1*1/148 s1*9/37 c''4 c''4 c''4"),
        "{}",
        res.text
    );
    assert_eq!(reported(&res, "duration_scaled").map(|r| r.0), Some(2));
}

#[test]
fn breves_are_written_and_longer_notes_tied_breves() {
    let typed =
        |ty: &str, dur: u32, dots: &str| note("C5", dur, &format!("<type>{ty}</type>{dots}"), "");
    let time = |n: u32| format!("<time><beats>{n}</beats><beat-type>2</beat-type></time>");
    let res = score("Violin", &time(4), &[&typed("breve", 8 * DIV, "")]);
    assert!(
        bar(&res, "violin.1").ends_with("c''\\breve }"),
        "{}",
        res.text
    );
    let res = score("Violin", &time(6), &[&typed("breve", 12 * DIV, "<dot/>")]);
    assert!(
        bar(&res, "violin.1").ends_with("c''\\breve. }"),
        "{}",
        res.text
    );
    // strict notation writes no \longa and no \maxima: tied breves, reported
    let res = score("Violin", &time(8), &[&typed("long", 16 * DIV, "")]);
    assert!(
        bar(&res, "violin.1").ends_with("c''\\breve~ c''\\breve }"),
        "{}",
        res.text
    );
    assert_eq!(
        reported(&res, "duration_scaled"),
        Some((1, vec!["long".into()]))
    );
    let res = score("Violin", &time(16), &[&typed("maxima", 32 * DIV, "")]);
    assert!(
        bar(&res, "violin.1").ends_with("c''\\breve~ c''\\breve~ c''\\breve~ c''\\breve }"),
        "{}",
        res.text
    );
    assert_eq!(
        reported(&res, "duration_scaled"),
        Some((1, vec!["maxima".into()]))
    );
}

#[test]
fn quarter_tones_are_written_as_the_nearest_semitone() {
    let pitch = |alter: &str| {
        format!(
            "<note><pitch><step>D</step><alter>{alter}</alter><octave>5</octave></pitch>\
             <duration>{DIV}</duration><voice>1</voice><type>quarter</type></note>"
        )
    };
    let res = score(
        "Violin",
        "",
        &[&format!(
            "{}{}{}{}",
            pitch("0.5"),
            pitch("-0.5"),
            pitch("1.5"),
            pitch("-1.5")
        )],
    );
    // a quarter tone between two semitones goes toward the natural
    assert!(
        bar(&res, "violin.1").ends_with("d''4 d''4 ds''4 df''4 }"),
        "{}",
        res.text
    );
    assert_eq!(reported(&res, "microtone").map(|r| r.0), Some(4));
}

#[test]
fn a_key_beyond_seven_accidentals_is_its_enharmonic_key() {
    let notes = |steps: &[(&str, i64)]| {
        steps
            .iter()
            .map(|(s, a)| {
                format!(
                    "<note><pitch><step>{s}</step><alter>{a}</alter><octave>4</octave></pitch>\
                     <duration>{DIV}</duration><voice>1</voice><type>quarter</type></note>"
                )
            })
            .collect::<String>()
    };
    // G# major (eight sharps) is Ab major, its notes respelled
    let res = score(
        "Violin",
        "<key><fifths>8</fifths></key>",
        &[&notes(&[("G", 1), ("A", 1), ("B", 1), ("F", 2)])],
    );
    let b = bar(&res, "violin.1");
    assert!(b.contains("\\key af \\major"), "{b}");
    assert!(b.ends_with("af'4 bf'4 c''4 g'4 }"), "{b}");
    assert!(res.text.contains("% Key:         Ab major"), "{}", res.text);
    // Fb major (eight flats) is E major
    let res = score(
        "Violin",
        "<key><fifths>-8</fifths></key>",
        &[&notes(&[("F", -1), ("G", -1), ("A", -1), ("B", -2)])],
    );
    let b = bar(&res, "violin.1");
    assert!(b.contains("\\key e \\major"), "{b}");
    assert!(b.ends_with("e'4 fs'4 gs'4 a'4 }"), "{b}");
    assert!(res.report.is_empty(), "{:?}", res.report);
}

#[test]
fn dynamics_without_a_command_are_the_nearest_dynamic() {
    let dynamic = |d: &str| {
        let res = score(
            "Violin",
            "",
            &[&four(&format!("<dynamics><{d}/></dynamics>"))],
        );
        let b = bar(&res, "violin.1");
        assert_eq!(
            reported(&res, "dynamic"),
            Some((1, vec![d.to_string()])),
            "{d}"
        );
        b
    };
    for (d, nearest) in [
        ("pppppp", "\\ppppp"),
        ("ffffff", "\\fffff"),
        ("sfpp", "\\sfp"),
        ("rf", "\\rfz"),
        ("sffz", "\\sfz"),
        ("sfzp", "\\sfp"),
    ] {
        let b = dynamic(d);
        assert!(b.contains(&format!("c''4{nearest} ")), "{d}: {b}");
        assert!(!b.contains("\\markup"), "{b}");
    }
    // piano then forte has no near dynamic: its letters in italics below the staff
    assert!(dynamic("pf").contains("c''4_\\markup { \\italic \"pf\" }"));
    for d in written::dynamic_names() {
        assert!(
            !d.is_empty() && d.chars().all(|c| "pfmrszn".contains(c)),
            "{d}"
        );
    }
}

#[test]
fn string_numbers_are_reported_not_written() {
    let res = score(
        "Violin",
        "",
        &[&four(
            "<technical><string>2</string><fingering>1</fingering></technical>",
        )],
    );
    let b = bar(&res, "violin.1");
    assert!(b.contains("c''4-1 "), "{b}");
    assert!(!b.contains("\\2"), "{b}");
    assert_eq!(
        reported(&res, "technical"),
        Some((1, vec!["string".into()]))
    );
}

#[test]
fn clefs_strict_notation_lacks_are_the_nearest_it_writes() {
    let clef = |sign: &str, line: u32, octave: i32| {
        let res = score(
            "Violin",
            &format!(
                "<clef><sign>{sign}</sign><line>{line}</line><clef-octave-change>{octave}\
                 </clef-octave-change></clef>"
            ),
            &[&four("")],
        );
        (bar(&res, "violin.1"), reported(&res, "clef"))
    };
    let (b, r) = clef("G", 2, -2);
    assert!(b.contains("\\clef \"treble_8\""), "{b}");
    assert_eq!(r, Some((1, vec!["treble_15".into()])));
    let (b, r) = clef("C", 3, -1);
    assert!(b.contains("\\clef alto "), "{b}");
    assert_eq!(r, Some((1, vec!["alto_8".into()])));
    let (b, r) = clef("F", 4, -1);
    assert!(b.contains("\\clef \"bass_8\""), "{b}");
    assert_eq!(r, None);
    for &c in written::clef_names() {
        assert!(!c.contains("15") && !c.contains("22"), "{c}");
    }
}

#[test]
fn marks_stand_at_a_bar_line() {
    let mid = |kind: &str| {
        format!(
            "{}{}{}{}{}",
            quarter(""),
            quarter(""),
            direction(kind),
            quarter(""),
            quarter("")
        )
    };
    let res = score(
        "Violin",
        "",
        &[
            &mid("<segno/>"),
            &mid("<rehearsal>B</rehearsal>"),
            &mid("<coda/>"),
            &format!("{}{}", four(""), direction("<segno/>")),
            &four(""),
        ],
    );
    // a segno and a rehearsal mark inside a bar move to its start, a coda inside a bar to its
    // end (a coda ends the bar before it); a segno after the last note of a bar
    // stands at the next bar line; each sign is one sign (`1`, not the count `\default`)
    // between the bar references of the assembly, a rehearsal mark a section label at the
    // start of its bar
    let text = squash(&res.text);
    for sign in [
        "{ \\segnoMark 1 \\violin.1 |",
        "\\violin.3 | \\codaMark 1 \\violin.4 |",
        "\\violin.4 | \\segnoMark 1 \\violin.5 |",
    ] {
        assert!(text.contains(sign), "{sign} in\n{}", res.text);
    }
    assert!(bar(&res, "violin.1").contains("\\time 4/4 c''4"));
    assert!(bar(&res, "violin.2").starts_with("violin.2 = { \\sectionLabel \"B\" c''4"));
    for k in 1..=5 {
        assert!(!bar(&res, &format!("violin.{k}")).contains("Mark"));
    }
    assert!(!res.text.contains("\\default") && !res.text.contains("\\mark "));
    assert_eq!(reported(&res, "direction"), None);
}

#[test]
fn a_sign_where_it_marks_nothing_goes_and_is_reported() {
    let mid = format!(
        "{}{}{}{}{}",
        quarter(""),
        quarter(""),
        direction("<coda/>"),
        quarter(""),
        quarter("")
    );
    // a coda ends the bar before it and a segno starts the bar after it: one before the first
    // bar or after the last marks nothing (the gate's `mark:edge`)
    let res = score(
        "Violin",
        "",
        &[
            &format!("{}{}", direction("<coda/>"), four("")),
            &format!("{}{}", four(""), direction("<segno/>")),
        ],
    );
    assert!(!res.text.contains("Mark"), "{}", res.text);
    let r = reported(&res, "direction").expect("reported");
    assert_eq!(r.0, 2, "{r:?}");
    assert!(r.1.contains(&"coda".to_string()) && r.1.contains(&"segno".to_string()));
    // a coda inside the first bar stands at its end, as inside any bar, unreported; a coda
    // after the last note ends the last bar
    let res = score(
        "Violin",
        "",
        &[&mid, &format!("{}{}", four(""), direction("<coda/>"))],
    );
    let text = squash(&res.text);
    assert!(
        text.contains("\\violin.1 | \\codaMark 1 \\violin.2 |"),
        "{}",
        res.text
    );
    assert_eq!(text.matches("\\codaMark 1").count(), 2, "{}", res.text);
    assert!(text.contains("\\violin.2 | \\codaMark 1 }"), "{}", res.text);
    assert_eq!(reported(&res, "direction"), None);
}

#[test]
fn a_sign_drawn_twice_or_in_a_barline_is_kept() {
    // one direction drawing the coda twice is the second coda (`\codaMark 2` draws two); a
    // third sign there is more than strict notation draws and reported
    let res = score(
        "Violin",
        "",
        &[
            &four(""),
            &format!("{}{}", four(""), direction("<coda/><coda/>")),
            &format!("{}{}", direction("<segno/><segno/><segno/>"), four("")),
        ],
    );
    let text = squash(&res.text);
    assert!(
        text.contains("\\violin.2 | \\codaMark 2 \\segnoMark 2 \\violin.3 |"),
        "{}",
        res.text
    );
    assert_eq!(
        reported(&res, "direction"),
        Some((1, vec!["segno".to_string()]))
    );
    // a segno in the left barline of bar 2 and a coda in the right barline of bar 2 (MusicXML
    // allows both there) stand at those bar lines
    let barline = |side: &str, sign: &str| {
        format!("<barline location=\"{side}\"><bar-style>regular</bar-style>{sign}</barline>")
    };
    let res = score(
        "Violin",
        "",
        &[
            &four(""),
            &format!(
                "{}{}{}",
                barline("left", "<segno/>"),
                four(""),
                barline("right", "<coda/>")
            ),
            &four(""),
        ],
    );
    let text = squash(&res.text);
    assert!(
        text.contains("\\violin.1 | \\segnoMark 1 \\violin.2 | \\codaMark 1 \\violin.3 |"),
        "{}",
        res.text
    );
    assert!(res.report.is_empty(), "{:?}", res.report);
}

#[test]
fn signs_of_a_later_part_stand_in_the_first_assembly() {
    let res = parts(&[
        ("Violin", "", &[four(""), four("")]),
        (
            "Viola",
            "",
            &[four(""), format!("{}{}", direction("<segno/>"), four(""))],
        ),
    ]);
    let text = squash(&res.text);
    assert!(
        text.contains("\\violin.1 | \\segnoMark 1 \\violin.2 |"),
        "{}",
        res.text
    );
    assert_eq!(text.matches("\\segnoMark").count(), 1, "{}", res.text);
}

/// `text` with its whitespace squashed to single spaces.
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn nothing_is_written_after_the_last_note() {
    let res = score(
        "Violin",
        "",
        &[&format!(
            "{}<attributes><clef><sign>F</sign><line>4</line></clef></attributes>{}{}",
            four(""),
            direction("<segno/>"),
            direction(
                "<metronome><beat-unit>quarter</beat-unit><per-minute>60</per-minute></metronome>"
            )
        )],
    );
    assert_eq!(
        bar(&res, "violin.1"),
        "violin.1 = { \\clef treble \\key c \\major \\time 4/4 c''4 c''4 c''4 c''4 }"
    );
    // the tempo there acts on nothing; it goes, and the report says so
    assert_eq!(
        reported(&res, "other"),
        Some((1, vec!["tempo".to_string()]))
    );
}

/// A score of parts `(name, attributes, measures)`: divisions [`DIV`], 4/4, treble clef, the
/// attributes (a key, a transposition) in the first measure.
fn parts(parts: &[(&str, &str, &[String])]) -> ImportResult {
    let mut list = String::new();
    let mut body = String::new();
    for (i, (name, attrs, measures)) in parts.iter().enumerate() {
        list.push_str(&format!(
            "<score-part id=\"P{i}\"><part-name>{name}</part-name></score-part>"
        ));
        body.push_str(&format!("<part id=\"P{i}\">"));
        for (j, m) in measures.iter().enumerate() {
            let head = if j == 0 {
                format!(
                    "<attributes><divisions>{DIV}</divisions>{attrs}<time><beats>4</beats>\
                     <beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef>\
                     </attributes>"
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
    read(
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list>{list}\
             </part-list>{body}</score-partwise>"
        )
        .as_bytes(),
    )
}

/// A metronome mark of `bpm` quarters a minute that sounds.
fn metronome(bpm: u32) -> String {
    format!(
        "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter\
         </beat-unit><per-minute>{bpm}</per-minute></metronome></direction-type>\
         <sound tempo=\"{bpm}\"/></direction>"
    )
}

/// `items` at `quarters` into a bar whose notes take it all: back to that moment and on to the
/// bar's end again.
fn at(quarters: u32, items: &str) -> String {
    let back = 4 * DIV - quarters * DIV;
    format!(
        "<backup><duration>{back}</duration></backup>{items}<forward><duration>{back}</duration>\
         </forward>"
    )
}

fn whole(p: &str) -> String {
    note(p, 4 * DIV, "<type>whole</type>", "")
}

#[test]
fn a_tempo_inside_a_held_note_stands_in_a_part_with_a_note_there() {
    // the flute, the first stream, holds a whole note where the oboe's tempo stands; the
    // flute's own tempo, inside the oboe's whole note, stands in the flute
    let res = parts(&[
        ("Flute", "", &[whole("C5"), four("")]),
        (
            "Oboe",
            "",
            &[
                format!(
                    "{}{}{}{}{}",
                    quarter(""),
                    quarter(""),
                    metronome(90),
                    quarter(""),
                    quarter("")
                ),
                format!("{}{}", whole("A4"), at(1, &metronome(60))),
            ],
        ),
    ]);
    assert_eq!(
        bar(&res, "flute.1"),
        "flute.1 = { \\clef treble \\time 4/4 c''1 }"
    );
    assert_eq!(
        bar(&res, "oboe.1"),
        "oboe.1 = { \\clef treble \\time 4/4 c''4 c''4 \\tempo 4 = 90 c''4 c''4 }"
    );
    // the oboe's second-bar tempo after its first quarter falls inside the oboe's whole
    // note, where the flute has a note
    assert_eq!(
        bar(&res, "flute.2"),
        "flute.2 = { c''4 \\tempo 4 = 60 c''4 c''4 c''4 }"
    );
    assert_eq!(bar(&res, "oboe.2"), "oboe.2 = { a'1 }");
    assert!(res.report.is_empty(), "{:?}", res.report);
}

#[test]
fn a_tempo_where_no_note_starts_goes_to_the_nearest_moment_and_is_reported() {
    // after the first quarter of two whole notes: the bar line before is nearer
    let res = parts(&[
        ("Flute", "", &[whole("C5"), whole("C5")]),
        (
            "Oboe",
            "",
            &[
                format!("{}{}", whole("A4"), at(1, &metronome(90))),
                whole("A4"),
            ],
        ),
    ]);
    assert!(
        bar(&res, "flute.1").ends_with("\\time 4/4 \\tempo 4 = 90 c''1 }"),
        "{}",
        res.text
    );
    assert_eq!(
        reported(&res, "other"),
        Some((1, vec!["tempo".to_string()]))
    );
    // the bar line before holds a tempo already: the next one
    let res = parts(&[
        (
            "Flute",
            "",
            &[format!("{}{}", metronome(60), whole("C5")), whole("C5")],
        ),
        (
            "Oboe",
            "",
            &[
                format!("{}{}", whole("A4"), at(1, &metronome(90))),
                whole("A4"),
            ],
        ),
    ]);
    assert!(
        bar(&res, "flute.1").ends_with("\\tempo 4 = 60 c''1 }"),
        "{}",
        res.text
    );
    assert_eq!(bar(&res, "flute.2"), "flute.2 = { \\tempo 4 = 90 c''1 }");
    assert_eq!(
        reported(&res, "other"),
        Some((1, vec!["tempo".to_string()]))
    );
    // inside a tuplet that opens the bar no tempo stands (`bar.placement`): its start is
    // nearer than the note after it
    // divisions 6: a triplet eighth is 2
    let triplet = |p: &str| {
        note(
            p,
            2,
            "<type>eighth</type><time-modification><actual-notes>3</actual-notes>\
             <normal-notes>2</normal-notes></time-modification>",
            "",
        )
    };
    let res = read(
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Flute</part-name></score-part></part-list><part id=\"P1\">\
             <measure number=\"1\"><attributes><divisions>6</divisions><time><beats>4</beats>\
             <beat-type>4</beat-type></time></attributes>{}{}{}{}{}</measure></part>\
             </score-partwise>",
            triplet("C5"),
            metronome(90),
            triplet("D5"),
            triplet("E5"),
            note("F5", 18, "<type>half</type><dot/>", "")
        )
        .as_bytes(),
    );
    assert!(
        bar(&res, "flute.1").contains("\\tempo 4 = 90 \\tuplet 3/2 { c''8 d''8 e''8 } f''2."),
        "{}",
        res.text
    );
    assert_eq!(
        reported(&res, "other"),
        Some((1, vec!["tempo".to_string()]))
    );
}

#[test]
fn a_second_tempo_at_a_moment_stands_only_with_the_same_speed() {
    // another speed: the first part's stands, the other is reported
    let res = parts(&[
        ("Flute", "", &[format!("{}{}", metronome(60), four(""))]),
        ("Oboe", "", &[format!("{}{}", metronome(90), four(""))]),
    ]);
    assert_eq!(res.text.matches("\\tempo").count(), 1, "{}", res.text);
    assert!(
        bar(&res, "flute.1").contains("\\tempo 4 = 60 c''4"),
        "{}",
        res.text
    );
    assert_eq!(
        reported(&res, "other"),
        Some((1, vec!["tempo".to_string()]))
    );
    // the same speed on a half note: nothing to report
    let half = "<direction placement=\"above\"><direction-type><metronome><beat-unit>half\
                </beat-unit><per-minute>30</per-minute></metronome></direction-type></direction>";
    let res = parts(&[
        ("Flute", "", &[format!("{}{}", metronome(60), four(""))]),
        ("Oboe", "", &[format!("{half}{}", four(""))]),
    ]);
    assert!(
        bar(&res, "flute.1").contains("\\tempo 4 = 60 c''4"),
        "{}",
        res.text
    );
    assert!(res.report.is_empty(), "{:?}", res.report);
    // a <sound> alone, then a text and a metronome mark of its speed: one tempo with the text
    // and the printed mark
    let allegro = "<direction placement=\"above\"><direction-type><words>Allegro</words>\
                   </direction-type><direction-type><metronome><beat-unit>quarter</beat-unit>\
                   <beat-unit-dot/><per-minute>80</per-minute></metronome></direction-type>\
                   </direction>";
    let res = parts(&[
        (
            "Flute",
            "",
            &[format!("<sound tempo=\"120\"/>{}", four(""))],
        ),
        ("Oboe", "", &[format!("{allegro}{}", four(""))]),
    ]);
    assert!(
        bar(&res, "flute.1").contains("\\tempo \"Allegro\" 4. = 80 c''4"),
        "{}",
        res.text
    );
    assert_eq!(res.text.matches("\\tempo").count(), 1, "{}", res.text);
    assert!(res.report.is_empty(), "{:?}", res.report);
}

#[test]
fn a_tempo_in_another_voice_or_staff_stands_there() {
    // a second voice of the flute's staff, then a piano's lower staff, give the tempo where
    // their note starts and every other stream holds one
    let voice = |p: &str, dur: u32, ty: &str, v: u32| {
        format!(
            "<note><pitch><step>{}</step><octave>{}</octave></pitch><duration>{dur}</duration>\
             <voice>{v}</voice><type>{ty}</type></note>",
            &p[..1],
            &p[1..]
        )
    };
    let tempo_in = |v: u32| {
        format!(
            "<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter\
             </beat-unit><per-minute>90</per-minute></metronome></direction-type><voice>{v}\
             </voice></direction>"
        )
    };
    let res = parts(&[(
        "Flute",
        "",
        &[format!(
            "{}<backup><duration>{}</duration></backup>{}{}{}{}",
            voice("C5", 4 * DIV, "whole", 1),
            4 * DIV,
            voice("A4", 2 * DIV, "half", 2),
            tempo_in(2),
            voice("A4", DIV, "quarter", 2),
            voice("A4", DIV, "quarter", 2)
        )],
    )]);
    assert!(
        res.text.contains("a'2 \\tempo 4 = 90 a'4 a'4"),
        "{}",
        res.text
    );
    assert!(res.report.is_empty(), "{:?}", res.report);
    let staff = |p: &str, dur: u32, ty: &str, s: u32| {
        format!(
            "<note><pitch><step>{}</step><octave>{}</octave></pitch><duration>{dur}</duration>\
             <voice>{s}</voice><type>{ty}</type><staff>{s}</staff></note>",
            &p[..1],
            &p[1..]
        )
    };
    let res = parts(&[(
        "Piano",
        "<staves>2</staves><clef number=\"2\"><sign>F</sign><line>4</line></clef>",
        &[format!(
            "{}<backup><duration>{}</duration></backup>{}<direction placement=\"below\">\
             <direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>90\
             </per-minute></metronome></direction-type><staff>2</staff></direction>{}{}",
            staff("C5", 4 * DIV, "whole", 1),
            4 * DIV,
            staff("C3", 2 * DIV, "half", 2),
            staff("G3", DIV, "quarter", 2),
            staff("C3", DIV, "quarter", 2)
        )],
    )]);
    assert!(res.text.contains("c2 \\tempo 4 = 90 g4 c4"), "{}", res.text);
    assert!(res.report.is_empty(), "{:?}", res.report);
}

/// Four quarters of `p`.
fn four_of(p: &str) -> String {
    let q = note(p, DIV, "<type>quarter</type>", "");
    q.repeat(4)
}

#[test]
fn every_pitched_part_takes_the_keys_most_parts_write() {
    // notes every key here holds (A), so the key most parts write is the score's
    let key = |fifths: i32| format!("<key><fifths>{fifths}</fifths></key>");
    let a = || four_of("A4");
    let res = parts(&[
        ("Violin", &key(0), &[a(), a()]),
        ("Viola", &key(2), &[a(), a()]),
        ("Cello", &key(2), &[a(), a()]),
    ]);
    for v in ["violin.1", "viola.1", "cello.1"] {
        assert!(
            bar(&res, v).contains("\\key d \\major \\time 4/4 a'4"),
            "{}",
            res.text
        );
    }
    assert_eq!(res.text.matches("\\key").count(), 3, "{}", res.text);
    // the notes name the key the bars write, not the first part's own
    assert!(res.text.contains("% Key:         D major"), "{}", res.text);
    let (count, details) = reported(&res, "other").expect("reported");
    assert_eq!((count, details), (1, vec!["key".to_string()]));
    // a key change two parts write and the third does not: the third takes it
    let change = format!("<attributes>{}</attributes>{}", key(1), a());
    let res = parts(&[
        ("Violin", &key(2), &[a(), change.clone()]),
        ("Viola", &key(2), &[a(), change]),
        ("Cello", &key(2), &[a(), a()]),
    ]);
    assert!(
        bar(&res, "cello.2").starts_with("cello.2 = { \\key g \\major a'4"),
        "{}",
        res.text
    );
    let other = res
        .report
        .iter()
        .find(|e| e.code == "other")
        .expect("reported");
    assert_eq!(other.bars, [ariolos_import::BarLabel::Label("2".into())]);
}

#[test]
fn a_part_without_a_key_signature_takes_the_scores_key() {
    // a horn in F written without a key signature, a viola with no key at all; the horn's
    // written E sounds A, written as it sounds; every part plays A, which each key here
    // holds, so the earliest part in concert pitch gives the key
    let horn = "<key><fifths>0</fifths></key><transpose><diatonic>-4</diatonic>\
                <chromatic>-7</chromatic></transpose>";
    let res = parts(&[
        ("Flute", "<key><fifths>2</fifths></key>", &[four_of("A4")]),
        ("Horn in F", horn, &[four_of("E5")]),
        ("Viola", "", &[four_of("A4")]),
    ]);
    assert_eq!(
        bar(&res, "hornInF.1"),
        "hornInF.1 = { \\clef treble \\key d \\major \\time 4/4 a'4 a'4 a'4 a'4 }"
    );
    assert!(
        bar(&res, "viola.1").contains("\\key d \\major"),
        "{}",
        res.text
    );
    assert_eq!(reported(&res, "other"), Some((2, vec!["key".to_string()])));
}

#[test]
fn an_enharmonic_key_is_spelled_in_the_scores_key() {
    // a Bb clarinet written in Ab major sounds in Gb major beside a flute in F# major: its
    // notes are spelled in F# major (Gb as F#, Bb as A#)
    let clarinet = "<key><fifths>-4</fifths></key><transpose><diatonic>-1</diatonic>\
                    <chromatic>-2</chromatic></transpose>";
    let notes = format!(
        "{}{}{}{}",
        note("Ab4", DIV, "<type>quarter</type>", ""),
        note("C5", DIV, "<type>quarter</type>", ""),
        note("Eb5", DIV, "<type>quarter</type>", ""),
        "<note><pitch><step>B</step><alter>-2</alter><octave>4</octave></pitch><duration>4\
         </duration><voice>1</voice><type>quarter</type></note>"
    );
    let res = parts(&[
        ("Flute", "<key><fifths>6</fifths></key>", &[four("")]),
        ("Clarinet in Bb", clarinet, &[notes]),
    ]);
    // Bbb sounds Abb, which F# major spells G
    assert_eq!(
        bar(&res, "clarinetInBb.1"),
        "clarinetInBb.1 = { \\clef treble \\key fs \\major \\time 4/4 fs'4 as'4 cs''4 g'4 }"
    );
    assert_eq!(reported(&res, "other"), Some((1, vec!["key".to_string()])));
}

#[test]
fn the_key_the_music_is_in_outweighs_parts_without_a_signature() {
    // two horns in F written without a key signature (F major as they sound) and a violin in
    // D major, all playing in D major: F major would leave the violin's F# outside the key
    let horn = "<key><fifths>0</fifths></key><transpose><diatonic>-4</diatonic>\
                <chromatic>-7</chromatic></transpose>";
    let violin = format!(
        "{}{}{}{}",
        note("D5", DIV, "<type>quarter</type>", ""),
        note("F#5", DIV, "<type>quarter</type>", ""),
        note("A5", DIV, "<type>quarter</type>", ""),
        note("D5", DIV, "<type>quarter</type>", "")
    );
    let res = parts(&[
        ("Horn in F", horn, &[four_of("E5")]),
        ("Horn in F", horn, &[four_of("E5")]),
        ("Violin", "<key><fifths>2</fifths></key>", &[violin]),
    ]);
    assert_eq!(
        res.text.matches("\\key d \\major").count(),
        3,
        "{}",
        res.text
    );
    assert!(!res.text.contains("\\key f"), "{}", res.text);
    // parts holding rests only do not vote: a flute and an oboe resting in C major beside a
    // violin playing in E major
    let rests = format!("{}{}", rest(2 * DIV, "half"), rest(2 * DIV, "half"));
    let e_major = format!(
        "{}{}{}{}",
        note("E5", DIV, "<type>quarter</type>", ""),
        note("G#5", DIV, "<type>quarter</type>", ""),
        note("B5", DIV, "<type>quarter</type>", ""),
        note("E5", DIV, "<type>quarter</type>", "")
    );
    let c = "<key><fifths>0</fifths></key>";
    let res = parts(&[
        ("Flute", c, std::slice::from_ref(&rests)),
        ("Oboe", c, std::slice::from_ref(&rests)),
        ("Violin", "<key><fifths>4</fifths></key>", &[e_major]),
    ]);
    assert_eq!(
        res.text.matches("\\key e \\major").count(),
        3,
        "{}",
        res.text
    );
}

#[test]
fn a_timpani_part_without_a_key_signature_keeps_none() {
    // strict notation lets a timpani staff write no key: it does not vote, takes
    // no key and is not reported, with no key or with C major in the source
    for timp in ["", "<key><fifths>0</fifths></key>"] {
        let res = parts(&[
            ("Violin", "<key><fifths>2</fifths></key>", &[four_of("A4")]),
            ("Timpani", timp, &[four_of("D3")]),
        ]);
        assert!(!bar(&res, "timpani.1").contains("\\key"), "{}", res.text);
        assert!(
            bar(&res, "violin.1").contains("\\key d \\major"),
            "{}",
            res.text
        );
        assert_eq!(reported(&res, "other"), None, "{}", res.text);
    }
}

#[test]
fn a_tie_ends_on_the_spelling_it_starts_from() {
    // F# tied over a change to G-flat major, the tied note spelled Gb: strict notation ties
    // equal spellings only (`music.tie`), so the note it ends on is written F#
    let tie = |p: &str, ty: &str| {
        note(
            p,
            DIV,
            &format!("<tie type=\"{ty}\"/><type>quarter</type>"),
            &format!("<tied type=\"{ty}\"/>"),
        )
    };
    let bar1 = format!(
        "{}{}{}{}",
        note("F#4", DIV, "<type>quarter</type>", ""),
        note("A#4", DIV, "<type>quarter</type>", ""),
        note("C#5", DIV, "<type>quarter</type>", ""),
        tie("F#5", "start")
    );
    let bar2 = format!(
        "<attributes><key><fifths>-6</fifths></key></attributes>{}{}{}{}",
        tie("Gb5", "stop"),
        note("Bb4", DIV, "<type>quarter</type>", ""),
        note("Db5", DIV, "<type>quarter</type>", ""),
        note("Gb4", DIV, "<type>quarter</type>", "")
    );
    let res = parts(&[("Flute", "<key><fifths>6</fifths></key>", &[bar1, bar2])]);
    assert!(bar(&res, "flute.1").ends_with("fs''4~ }"), "{}", res.text);
    assert!(
        bar(&res, "flute.2").starts_with("flute.2 = { \\key gf \\major fs''4 bf'4"),
        "{}",
        res.text
    );
}

#[test]
fn another_mode_of_the_same_signature_takes_the_scores_key_reported() {
    let res = parts(&[
        (
            "Violin",
            "<key><fifths>2</fifths><mode>major</mode></key>",
            &[four("")],
        ),
        (
            "Viola",
            "<key><fifths>2</fifths><mode>minor</mode></key>",
            &[four("")],
        ),
    ]);
    assert!(
        bar(&res, "viola.1").contains("\\key d \\major"),
        "{}",
        res.text
    );
    // the signature drawn is the same; the key written is not
    assert_eq!(reported(&res, "other"), Some((1, vec!["key".to_string()])));
}

#[test]
fn of_two_keys_the_one_a_part_in_concert_pitch_writes_is_the_scores() {
    // a horn in F without a key signature before a piano in D major: one part each, both
    // playing A, which both keys hold, and the piano's written key is the concert key
    let horn = "<key><fifths>0</fifths></key><transpose><diatonic>-4</diatonic>\
                <chromatic>-7</chromatic></transpose>";
    let res = parts(&[
        ("Horn in F", horn, &[four_of("E5")]),
        ("Piano", "<key><fifths>2</fifths></key>", &[four_of("A4")]),
    ]);
    assert!(
        bar(&res, "hornInF.1").contains("\\key d \\major \\time 4/4 a'4"),
        "{}",
        res.text
    );
    assert!(
        bar(&res, "piano.1").contains("\\key d \\major"),
        "{}",
        res.text
    );
    assert!(res.text.contains("% Key:         D major"), "{}", res.text);
    assert_eq!(reported(&res, "other"), Some((1, vec!["key".to_string()])));
}

#[test]
fn notes_too_short_to_write_alone_leave_the_import_empty() {
    // a 1024th and its rest: strict notation writes neither as a note, so no note is left
    let res = ariolos_import::read_musicxml(
        b"<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
          id=\"P1\"><part-name>Violin</part-name></score-part></part-list><part id=\"P1\">\
          <measure number=\"1\"><attributes><divisions>256</divisions><time><beats>4</beats>\
          <beat-type>4</beat-type></time></attributes><note><pitch><step>C</step><octave>5\
          </octave></pitch><duration>1</duration><voice>1</voice><type>1024th</type></note>\
          <note><rest/><duration>1023</duration><voice>1</voice></note></measure></part>\
          </score-partwise>",
        &ariolos_import::Options::default(),
    );
    let err = res.expect_err("nothing to write");
    assert_eq!(err.code, ariolos_import::FailureCode::Empty);
}

#[test]
fn a_pedal_release_with_no_pedal_down_is_dropped() {
    let pedal = |ty: &str| direction(&format!("<pedal type=\"{ty}\"/>"));
    // a release with none down goes, a change with none down only presses; on a note
    // split into tied pieces the release of a change stays at its moment, with the press
    let res = score(
        "Piano",
        "<time><beats>5</beats><beat-type>4</beat-type></time>",
        &[
            &format!("{}{}{}", pedal("stop"), four(""), quarter("")),
            &format!("{}{}{}", pedal("change"), four(""), quarter("")),
            &format!("{}{}", pedal("change"), note("C5", 5 * DIV, "", "")),
            &format!("{}{}{}", pedal("stop"), four(""), quarter("")),
        ],
    );
    assert!(
        bar(&res, "piano.1").ends_with("c''4 c''4 c''4 c''4 c''4 }"),
        "{}",
        res.text
    );
    assert!(
        bar(&res, "piano.2").contains("{ c''4\\sustainOn c''4"),
        "{}",
        res.text
    );
    assert!(
        bar(&res, "piano.3").contains("c''1~\\sustainOff\\sustainOn c''4 }"),
        "{}",
        res.text
    );
    assert!(
        bar(&res, "piano.4").contains("{ c''4\\sustainOff c''4"),
        "{}",
        res.text
    );
}

#[test]
fn bar_lines_are_the_double_or_final_bar_line_or_none() {
    let styled = |style: &str| {
        let res = score(
            "Violin",
            "",
            &[
                &format!(
                    "{}<barline location=\"right\"><bar-style>{style}</bar-style></barline>",
                    four("")
                ),
                &four(""),
            ],
        );
        let asm = res
            .text
            .lines()
            .skip_while(|l| !l.starts_with("violin = {"))
            .collect::<Vec<_>>()
            .join(" ");
        (asm, reported(&res, "barline"))
    };
    for (style, written, report) in [
        ("light-heavy", Some("|."), false),
        ("light-light", Some("||"), false),
        ("heavy-light", Some("||"), true),
        ("heavy-heavy", Some("||"), true),
        ("heavy", Some("||"), true),
        ("dashed", None, true),
        ("dotted", None, true),
        ("tick", None, true),
        ("short", None, true),
    ] {
        let (asm, r) = styled(style);
        match written {
            Some(w) => assert!(
                asm.contains(&format!("\\violin.1 \\bar \"{w}\"")),
                "{style}: {asm}"
            ),
            None => assert!(!asm.contains("\\bar"), "{style}: {asm}"),
        }
        assert_eq!(r.is_some(), report, "{style}");
        if let Some(w) = written {
            assert!(written::bar_lines().contains(&w));
        }
    }
}

#[test]
fn a_repeat_ends_before_its_final_bar_line_and_counts_at_most_999() {
    let fwd = "<barline location=\"left\"><repeat direction=\"forward\"/></barline>";
    let bwd = |times: &str| {
        format!(
            "<barline location=\"right\"><bar-style>light-heavy</bar-style>\
             <ending number=\"1\" type=\"stop\"/><repeat direction=\"backward\"{times}/>\
             </barline>"
        )
    };
    let ending = |loc: &str, num: &str, ty: &str| {
        format!("<barline location=\"{loc}\"><ending number=\"{num}\" type=\"{ty}\"/></barline>")
    };
    let res = score(
        "Violin",
        "",
        &[
            &format!("{fwd}{}", four("")),
            &format!("{}{}{}", ending("left", "1", "start"), four(""), bwd("")),
            &format!(
                "{}{}{}<barline location=\"right\"><bar-style>light-heavy</bar-style></barline>",
                ending("left", "2", "start"),
                four(""),
                ending("right", "2", "discontinue")
            ),
        ],
    );
    let text = res.text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        text.contains("\\alternative { { \\violin.2 | } { \\violin.3 | } } \\bar \"|.\" }"),
        "{}",
        res.text
    );
    let res = score(
        "Violin",
        "",
        &[
            &format!("{fwd}{}{}", four(""), bwd(" times=\"5000\"")),
            &four(""),
        ],
    );
    assert!(res.text.contains("\\repeat volta 999 {"), "{}", res.text);
}

#[test]
fn a_drum_staff_with_two_voices_is_one_stream() {
    let drum = |key: u32, ty: &str, dur: u32, voice: u32| {
        format!(
            "<note><unpitched><display-step>C</display-step><display-octave>5</display-octave>\
             </unpitched><duration>{dur}</duration><instrument id=\"I{key}\"/><voice>{voice}\
             </voice><type>{ty}</type></note>"
        )
    };
    let kit: String = [36, 38, 42]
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
    let measures = [
        format!(
            "<attributes><divisions>{DIV}</divisions><time><beats>4</beats><beat-type>4\
             </beat-type></time><clef><sign>percussion</sign></clef></attributes>\
             {}{}{}{}<backup><duration>16</duration></backup>{}{}",
            drum(42, "quarter", DIV, 1),
            drum(42, "quarter", DIV, 1),
            drum(42, "quarter", DIV, 1),
            drum(42, "quarter", DIV, 1),
            drum(36, "half", 2 * DIV, 2),
            drum(38, "half", 2 * DIV, 2)
        ),
        format!(
            "<direction><direction-type><octave-shift type=\"down\" size=\"8\"/>\
             </direction-type></direction>{}",
            drum(42, "whole", 4 * DIV, 1)
        ),
        rest(4 * DIV, "whole"),
    ];
    let body: String = measures
        .iter()
        .enumerate()
        .map(|(i, m)| format!("<measure number=\"{}\">{m}</measure>", i + 1))
        .collect();
    let res = read(
        format!(
            "<?xml version=\"1.0\"?><score-partwise version=\"4.0\"><part-list><score-part \
             id=\"P1\"><part-name>Drums</part-name>{kit}</score-part></part-list><part id=\"P1\">\
             {body}</part></score-partwise>"
        )
        .as_bytes(),
    );
    let t = &res.text;
    // no \new DrumVoice: the voices are `<< \\ >>` in the bars, the time in the assembly
    assert!(!t.contains("DrumVoice") && !t.contains("VoiceTwo"), "{t}");
    assert_eq!(
        bar(&res, "drumsPart.1"),
        "drumsPart.1 = \\drummode { << { hh4 hh4 hh4 hh4 } \\\\ { bd2 sn2 } >> }"
    );
    // the second voice silent: the first stems up still; no octave sign on a drum staff
    assert_eq!(
        bar(&res, "drumsPart.2"),
        "drumsPart.2 = \\drummode { << { hh1 } \\\\ { s1 } >> }"
    );
    assert_eq!(bar(&res, "drumsPart.3"), "drumsPart.3 = \\drummode { r1 }");
    assert!(
        t.contains("drumsPart = { \\time 4/4 \\drumsPart.1 | \\drumsPart.2 |"),
        "{t}"
    );
    assert!(
        t.contains(
            "\\new DrumStaff = \"drumsPart\" \\with { instrumentName = \"Drums\" } \\drumsPart"
        ),
        "{t}"
    );
}

#[test]
fn an_elision_joins_the_words_it_has() {
    let sung = |lyric: &str| {
        format!(
            "<note><pitch><step>C</step><octave>5</octave></pitch><duration>{DIV}</duration>\
             <voice>1</voice><type>quarter</type>{lyric}</note>"
        )
    };
    let res = score(
        "Voice",
        "",
        &[&format!(
            "{}{}{}{}",
            sung(
                "<lyric number=\"1\"><syllabic>single</syllabic><text>che</text><elision/>\
                  <syllabic>single</syllabic><text>a</text></lyric>"
            ),
            sung(
                "<lyric number=\"1\"><syllabic>single</syllabic><text>b</text><elision/>\
                  <syllabic>single</syllabic><text></text></lyric>"
            ),
            sung("<lyric number=\"1\"><syllabic>single</syllabic><text>c</text></lyric>"),
            quarter("")
        )],
    );
    assert!(
        res.text
            .contains("\\lyricmode { \\set stanza = \"1\" che~a b c }"),
        "{}",
        res.text
    );
    assert!(res
        .report
        .iter()
        .any(|r| r.code == "other" && r.details.contains(&"lyric".to_string())));
}

#[test]
fn one_breath_sign_follows_a_note_or_rest() {
    let rest_measure = format!(
        "<note><rest measure=\"yes\"/><duration>{}</duration><voice>1</voice><notations>\
         <articulations><breath-mark/></articulations></notations></note>",
        4 * DIV
    );
    let res = score(
        "Violin",
        "",
        &[
            &four("<articulations><breath-mark/><caesura/></articulations>"),
            &rest_measure,
            &four(""),
        ],
    );
    // the first of two signs; none after a whole-bar rest (both reported)
    assert!(
        bar(&res, "violin.1").contains("c''4 \\breathe c''4"),
        "{}",
        res.text
    );
    assert!(!res.text.contains("\\caesura"), "{}", res.text);
    assert_eq!(bar(&res, "violin.2"), "violin.2 = { R1 }");
    assert_eq!(
        reported(&res, "articulation"),
        Some((2, vec!["caesura".into(), "breathe".into()]))
    );
}

#[test]
fn the_written_lists_name_what_the_tables_write() {
    let scripts = written::script_names();
    for s in [
        "accent",
        "marcato",
        "flageolet",
        "fermata",
        "veryshortfermata",
        "espressivo",
    ] {
        assert!(scripts.contains(&s), "{s}");
    }
    assert!(!scripts.contains(&"harmonic"));
    let dynamics = written::dynamic_names();
    assert!(dynamics.contains(&"rfz") && !dynamics.contains(&"rf") && !dynamics.contains(&"pf"));
    assert!(written::commands().contains(&"sustainOn"));
}
