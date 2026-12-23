//! Voices of a MusicXML piano part that move between its two staves: one stream with
//! `\change Staff`.

use ariolos_import::{read_musicxml, ImportResult, Options};

/// A quarter (`"C5"`) or a rest (`"r"`), its voice, staff and inner elements.
fn q(note: &str, voice: u8, staff: u8, inner: &str) -> String {
    let what = match note.split_at(1) {
        ("r", _) => "<rest/>".to_string(),
        (step, octave) => {
            format!("<pitch><step>{step}</step><octave>{octave}</octave></pitch>")
        }
    };
    format!(
        "<note>{what}<duration>1</duration><voice>{voice}</voice><type>quarter</type>\
         <staff>{staff}</staff>{inner}</note>"
    )
}

/// Quarters `NOTE@staff` of one voice.
fn line(notes: &str, voice: u8) -> String {
    notes
        .split_whitespace()
        .map(|n| {
            let (note, staff) = n.split_once('@').unwrap();
            q(note, voice, staff.parse().unwrap(), "")
        })
        .collect()
}

const BACK: &str = "<backup><duration>4</duration></backup>";

fn piano(bars: &[String]) -> String {
    let mut out = String::from(
        "<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>Piano</part-name>\
         </score-part></part-list><part id=\"P1\">",
    );
    for (i, bar) in bars.iter().enumerate() {
        let head = "<attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time>\
            <staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef>\
            <clef number=\"2\"><sign>F</sign><line>4</line></clef></attributes>";
        let head = if i == 0 { head } else { "" };
        out.push_str(&format!(
            "<measure number=\"{}\">{head}{bar}</measure>",
            i + 1
        ));
    }
    out + "</part></score-partwise>"
}

fn import(bars: &[String]) -> ImportResult {
    read_musicxml(piano(bars).as_bytes(), &Options::default()).unwrap()
}

/// The bars of a stream, without the signs at the start of bar 1.
fn bars(text: &str, stream: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with(&format!("{stream}.")))
        .map(|l| {
            let bar = l
                .split_once('{')
                .unwrap()
                .1
                .trim_end()
                .trim_end_matches('}');
            let bar = bar
                .replace("\\change Staff = \"piano", "<")
                .replace("er\"", "er>");
            let words: Vec<_> = bar.split_whitespace().collect();
            let at = words.iter().position(|w| *w == "4/4").map_or(0, |i| i + 1);
            words[at..].join(" ")
        })
        .collect()
}

#[test]
fn a_moving_voice_is_one_stream_with_staff_changes() {
    let low = |notes| format!("{BACK}{}", line(notes, 5));
    let bars_in = [
        line("C5@1 r@1 G3@2 E3@2", 1) + &low("C3@2 C3@2 C3@2 C3@2"),
        // A bar of the voice on the other staff alone; that staff's own voice rests.
        line("C3@2 E3@2 G3@2 r@2", 1),
        line("C5@1 G4@1 E4@1 C4@1", 1) + &low("C3@2 E3@2 G3@2 C4@1"),
    ];
    let r = import(&bars_in);
    assert_eq!(
        bars(&r.text, "pianoUpper"),
        [
            "c''4 r4 <Lower> g4 e4 <Upper>",
            "<Lower> c4 e4 g4 r4 <Upper>",
            "c''4 g'4 e'4 c'4",
        ],
        "{}",
        r.text
    );
    assert_eq!(
        bars(&r.text, "pianoLower"),
        ["c4 c4 c4 c4", "s1", "c4 e4 g4 <Upper> c'4 <Lower>"],
        "{}",
        r.text
    );
    assert!(r.report.is_empty(), "{:?}", r.report);
}

#[test]
fn voices_numbered_by_staff_or_sung_do_not_move() {
    // Voice 1 of the upper staff has nothing to do with voice 1 of the lower one.
    let both = line("C5@1 G4@1 E4@1 C4@1", 1) + BACK + &line("C3@2 E3@2 G3@2 C4@2", 1);
    let r = import(&[line("C5@1 G4@1 C3@2 E3@2", 1), both]);
    assert!(!r.text.contains("\\change"), "{}", r.text);

    let sung = "<lyric><syllabic>single</syllabic><text>la</text></lyric>";
    let r = import(&[q("C5", 1, 1, sung) + &line("G4@1 C3@2 E3@2", 1)]);
    assert!(!r.text.contains("\\change"), "{}", r.text);
}

#[test]
fn signs_of_a_staff_stay_in_the_streams_of_the_staff() {
    let shift = |ty: &str, staff: u8| {
        format!(
            "<direction><direction-type><octave-shift type=\"{ty}\" size=\"8\"/></direction-type>\
             <voice>1</voice><staff>{staff}</staff></direction>"
        )
    };
    let clef = "<attributes><clef number=\"2\"><sign>G</sign><line>2</line></clef></attributes>";
    let upper = shift("down", 1)
        + &line("C6@1", 1)
        + &q("C4", 1, 2, "")
        + clef
        + &line("E4@2", 1)
        + &shift("stop", 1)
        + &line("C5@1", 1);
    let r = import(&[upper + BACK + &line("C3@2 C3@2 C4@2 C4@2", 5)]);
    assert_eq!(
        bars(&r.text, "pianoUpper"),
        ["\\ottava #1 c'''4 <Lower> c'4 e'4 <Upper> \\ottava #0 c''4"],
        "{}",
        r.text
    );
    assert_eq!(
        bars(&r.text, "pianoLower"),
        ["c4 c4 \\clef treble c'4 c'4"],
        "{}",
        r.text
    );
}

#[test]
fn a_tie_or_trill_line_does_not_cross_the_staves() {
    let tie =
        |ty: &str| format!("<tie type=\"{ty}\"/><notations><tied type=\"{ty}\"/></notations>");
    let wavy = |ty: &str| {
        format!("<notations><ornaments><wavy-line type=\"{ty}\"/></ornaments></notations>")
    };
    let r = import(&[
        q("C4", 1, 1, &tie("start")) + &q("C4", 1, 2, &tie("stop")) + &line("E4@1 G4@1", 1),
        q("C5", 1, 1, &wavy("start")) + &q("C4", 1, 2, &wavy("stop")) + &line("E4@1 G4@1", 1),
    ]);
    let upper = bars(&r.text, "pianoUpper");
    assert!(
        !r.text.contains('~') && !r.text.contains("TrillSpan"),
        "{upper:?}"
    );
    assert!(upper[1].starts_with("c''4\\trill <Lower> c'4"), "{upper:?}");
    let codes: Vec<_> = r.report.iter().map(|e| e.code.to_string()).collect();
    assert_eq!(codes, ["ornament_simplified", "other"], "{:?}", r.report);
}

#[test]
fn the_pedal_is_released_on_the_staff_that_pressed_it() {
    let pedal = |ty: &str| {
        format!(
            "<direction><direction-type><pedal type=\"{ty}\"/></direction-type>\
             <voice>1</voice><staff>2</staff></direction>"
        )
    };
    let r = import(&[line("C5@1", 1)
        + &pedal("start")
        + &line("G3@2 E3@2", 1)
        + &pedal("stop")
        + &line("C5@1", 1)
        + BACK
        + &line("C3@2 C3@2 C3@2 C3@2", 5)]);
    assert_eq!(
        bars(&r.text, "pianoUpper"),
        ["c''4 <Lower> g4\\sustainOn e4 <Upper> c''4"],
        "{}",
        r.text
    );
    assert_eq!(bars(&r.text, "pianoLower"), ["c4 c4 c4 c4\\sustainOff"]);
}
