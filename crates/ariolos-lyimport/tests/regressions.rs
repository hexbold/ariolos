//! Import cases that need more than a fixture: repeated runs, a bounded run time or a look at
//! a part of the output. Cases that need a whole file and its output live in the fixture
//! groups.

use ariolos_lyimport::{import_ly, LyError, LyImport, Options};

fn import(src: &str) -> Result<LyImport, LyError> {
    import_ly(src, &Options::default())
}

fn codes(r: &LyImport) -> Vec<&str> {
    r.report.iter().map(|e| e.code.as_str()).collect()
}

/// The first refusal's code.
fn refused(src: &str) -> String {
    match import(src) {
        Err(LyError::Refused(v)) => v[0].code.clone(),
        other => panic!("not refused: {other:?}"),
    }
}

/// A mark in one staff and the same words written in another: the section-label excuse must
/// pair the mark with the words the conversion made on every run, whatever order the staves
/// are visited in.
#[test]
fn a_section_label_beside_the_same_words_converts_every_time() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"Mark\" tagline = ##f }\nup.1 = { c''1 }\nup.2 = { d''1 }\nmid.1 = { c'1 }\nmid.2 = { d'1^\"Coda\" }\nlow.1 = { c1 }\nlow.2 = { d1 }\nup = { \\clef treble \\key c \\major \\time 4/4 \\up.1 | \\mark \"Coda\" \\up.2 | }\nmid = { \\clef treble \\key c \\major \\time 4/4 \\mid.1 | \\mid.2 | }\nlow = { \\clef bass \\key c \\major \\time 4/4 \\low.1 | \\low.2 | }\n\\score { << \\new Staff \\with { midiInstrument = \"flute\" } \\up \\new Staff \\with { midiInstrument = \"oboe\" } \\mid \\new Staff \\with { midiInstrument = \"cello\" } \\low >> \\layout { } \\midi { } }\n";
    for _ in 0..20 {
        let r = import(src).expect("converts");
        assert!(codes(&r).contains(&"ly.section_label"), "{:?}", codes(&r));
    }
}

/// A name LilyPond's lexer reads as a note, rest, spacer or chord repeat is no variable name:
/// the strict check refuses it, so a converted file never holds one.
#[test]
fn note_names_are_no_stream_names() {
    let strict = |stream: &str| {
        format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n{stream}.1 = {{ c''1 }}\n{stream} = {{ \\clef treble \\key c \\major \\time 4/4 \\{stream}.1 | }}\n\\score {{ \\new Staff \\with {{ midiInstrument = \"flute\" }} \\{stream} \\layout {{}} \\midi {{}} }}\n"
        )
    };
    for bad in ["s", "a", "es", "bf", "r", "R", "q"] {
        let v = ariolos_lyimport::strict::check_source(&strict(bad)).unwrap();
        assert!(
            v.errors.iter().any(|e| e.code == "name.keyword"),
            "{bad}: {:?}",
            v.errors
        );
    }
    assert!(ariolos_lyimport::strict::check_source(&strict("sop"))
        .unwrap()
        .errors
        .is_empty());
}

/// A refusal of music cut into bars names the bar where the problem is, not the first bar of
/// the music.
#[test]
fn cut_refusals_name_their_bar() {
    let at = |music: &str| {
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"x\" tagline = ##f }}\nmusic = {{\n  {music}\n}}\n\\score {{ \\new Staff \\music \\layout {{ }} \\midi {{ }} }}\n"
        );
        match import(&src) {
            Err(LyError::Refused(v)) => (v[0].code.clone(), v[0].at.clone().unwrap_or_default()),
            other => panic!("{music}: {other:?}"),
        }
    };
    assert_eq!(
        at("c'1 | d'1 | e'1 | e'2 f'1 g'2 |"),
        ("cross_bar".into(), "music.4".into())
    );
    assert_eq!(
        at("c'1 | c'1 | c'2 | d'2 e'2 f'2 |"),
        ("barcheck".into(), "music.3".into())
    );
    assert_eq!(
        at("\\time 3/4 R2.*3 | c'2. | s2.*2 | R2.*2 | d'2. | R2.*2\\fermata | f'2."),
        ("cross_bar".into(), "music.10".into())
    );
}

/// Nested `\repeat unfold` multiplies: the import stops before writing a million notes out.
#[test]
fn music_written_out_has_a_budget() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"x\" tagline = ##f }\nmusic = { \\repeat unfold 999 { \\repeat unfold 992 { c'16 } } }\n\\score { \\new Staff \\music \\layout { } \\midi { } }\n";
    let start = std::time::Instant::now();
    match import(src) {
        Err(LyError::Failed(f)) => assert_eq!(f.code, ariolos_import::FailureCode::TooLarge),
        other => panic!("{other:?}"),
    }
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    // variable references multiply as well
    // (`va` …: LilyPond reads `a = …` as a note, not a name)
    let refs = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"x\" tagline = ##f }\nva = { c'16 c'16 c'16 c'16 c'16 c'16 c'16 c'16 c'16 c'16 }\nvb = { \\va \\va \\va \\va \\va \\va \\va \\va \\va \\va }\nvc = { \\vb \\vb \\vb \\vb \\vb \\vb \\vb \\vb \\vb \\vb }\nvd = { \\vc \\vc \\vc \\vc \\vc \\vc \\vc \\vc \\vc \\vc }\nve = { \\vd \\vd \\vd \\vd \\vd \\vd \\vd \\vd \\vd \\vd }\nmusic = { \\ve \\ve \\ve }\n\\score { \\new Staff \\music \\layout { } \\midi { } }\n";
    assert!(matches!(import(refs), Err(LyError::Failed(_))));
}

/// Of a `\score`'s header LilyPond prints `piece` and `opus`: those move to the top header.
#[test]
fn a_score_header_of_printed_fields_merges() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" composer = \"C\" tagline = ##f }\nmel.1 = { c''1 }\nmel = { \\clef treble \\key c \\major \\time 4/4 \\mel.1 | }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\mel \\header { piece = \"P\" composer = \"C\" } \\layout { } \\midi { } }\n";
    let r = import(src).expect("converts");
    assert!(codes(&r).contains(&"ly.header"), "{:?}", codes(&r));
    assert!(r.text.contains("piece = \"P\""), "{}", r.text);
    // a field LilyPond does not print from there
    let unprinted = src.replace("composer = \"C\" }", "composer = \"D\" }");
    assert_eq!(refused(&unprinted), "header.field");
}

/// A tie across grace notes of another pitch stays: LilyPond ties through them.
#[test]
fn a_tie_across_a_grace_note_of_another_pitch_stays() {
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"x\" tagline = ##f }\nfl.1 = { c'2~ \\grace d'8 c'2 }\nflute = { \\clef treble \\key c \\major \\time 4/4 \\fl.1 | }\n\\score { \\new Staff \\with { midiInstrument = \"flute\" } \\flute \\layout { } \\midi { } }\n";
    let r = import(src).expect("converts");
    assert!(r.text.contains("c'2~ \\grace"), "{}", r.text);
}

const HEAD: &str =
    "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"x\" tagline = ##f }\n";

/// LilyPond plays a kit name in other case on a melodic channel (`percussion?` reads the name
/// as written): on a DrumStaff that is `ly.drums_midi`, not a kit replaced by the standard one.
#[test]
fn a_kit_name_in_other_case_is_no_kit() {
    let drums = format!("{HEAD}dr.1 = \\drummode {{ bd4 sn4 bd4 sn4 }}\ndr = {{ \\time 4/4 \\dr.1 | }}\n\\score {{ \\new DrumStaff \\with {{ midiInstrument = \"Room Kit\" }} \\dr \\layout {{ }} \\midi {{ }} }}\n");
    let r = import(&drums).expect("converts");
    assert!(codes(&r).contains(&"ly.drums_midi"), "{:?}", codes(&r));
    assert!(!codes(&r).contains(&"ly.drums_kit"), "{:?}", codes(&r));
    // the exact name is LilyPond's kit
    let kit = drums.replace("Room Kit", "room kit");
    assert!(codes(&import(&kit).expect("converts")).contains(&"ly.drums_kit"));
}

/// Bars cut from inline music do not exist in the source: refusals there name the line the
/// bar's music was written on.
#[test]
fn refusals_in_cut_bars_name_the_bar_line() {
    // a tuplet span (refused by the strict check) in the third bar, on line 8
    let src = format!("{HEAD}\\score {{\n  \\new Staff {{\n    c'1 |\n    c'1 |\n    c'2 \\tuplet 3/2 4 {{ c'8 d' e' f' g' a' }} |\n    d'1 |\n  }}\n}}\n");
    match import(&src) {
        Err(LyError::Refused(v)) => {
            assert_eq!(v[0].at.as_deref(), Some("staffA.3"), "{v:?}");
            assert_eq!(v[0].line, Some(8), "{v:?}");
        }
        other => panic!("not refused: {other:?}"),
    }
    // a refusal of the transforms in a cut bar of one of two staves: that staff's line
    let grace = format!("{HEAD}\\score {{\n  <<\n    \\new Staff {{ c''1 | d''1 | }}\n    \\new Staff {{\n      \\clef bass c1 |\n      \\grace b,8 c1 |\n    }}\n  >>\n}}\n");
    match import(
        &grace
            .replace("d''1 |", "\\time 3/4 d''2. |")
            .replace("\\grace b,8 c1", "\\grace b,8 c2."),
    ) {
        Err(LyError::Refused(v)) => {
            assert_eq!(
                (v[0].code.as_str(), v[0].line),
                ("bar.placement", Some(9)),
                "{v:?}"
            );
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// A whole-bar rest repeated 50 000 times is one item but 50 000 bars: it counts so, and
/// the run stays linear.
#[test]
fn a_long_rest_counts_by_its_bars() {
    let src = format!("{HEAD}\\score {{ \\new Staff {{ R1*300000 | c'1 | }} }}\n");
    match import(&src) {
        Err(LyError::Failed(f)) => assert_eq!(f.code, ariolos_import::FailureCode::TooLarge),
        other => panic!("{other:?}"),
    }
    let start = std::time::Instant::now();
    let src = format!("{HEAD}\\score {{ \\new Staff {{ R1*2000 | c'1 | }} }}\n");
    import(&src).expect("converts");
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// `\repeat unfold` keeps comments only in its first copy, also those between the endings of
/// a repeat inside it.
#[test]
fn an_unfolded_volta_keeps_its_comments_once() {
    let src = format!("{HEAD}\\score {{ \\new Staff {{ c'1 | \\repeat unfold 2 {{ \\repeat volta 3 {{ d'1 | }} \\alternative {{ \\volta 1,2 {{ e'1 | }} % three\n \\volta 3 {{ f'1 | }} }} }} g'1 | }} \\layout {{ }} \\midi {{ }} }}\n");
    let r = import(&src).expect("converts");
    assert_eq!(r.text.matches("% three").count(), 1, "{}", r.text);
}

/// Comments keep their order where the import moves them: a `%{ %}` before line comments at
/// a bar start, a `\set`'s end-of-line comment into the `\with` it moves to, the comments of a
/// pickup helper defined after the bars into bar `0`, the comment after a definition that moves
/// to the tail.
#[test]
fn moved_comments_keep_their_order() {
    let order = |text: &str, lines: &[&str]| {
        let at: Vec<usize> = lines
            .iter()
            .map(|l| {
                text.find(l)
                    .unwrap_or_else(|| panic!("{l} missing:\n{text}"))
            })
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{lines:?}:\n{text}");
    };
    let block = format!("{HEAD}music = {{\n  c'1 |\n  %{{ FIRST %}}\n  % SECOND\n  d'1 |\n}}\n\\score {{ \\new Staff \\music \\layout {{ }} \\midi {{ }} }}\n");
    order(
        &import(&block).expect("converts").text,
        &["FIRST", "SECOND", "music.2 ="],
    );
    let set = format!("{HEAD}mel.1 = {{ c''1 }}\nmelody = {{\n  \\set Staff.instrumentName = \"Flute\" % printed first\n  \\clef treble \\key c \\major \\time 4/4\n  \\mel.1 |\n}}\n\\score {{ \\new Staff \\with {{\n    % the names\n    midiInstrument = \"flute\"\n  }} \\melody \\layout {{ }} \\midi {{ }} }}\n");
    let r = import(&set).expect("converts");
    order(
        &r.text,
        &[
            "\\with {",
            "% the names",
            "% printed first",
            "instrumentName",
        ],
    );
    assert_eq!(r.text.matches("% printed first").count(), 1, "{}", r.text);
    let pickup = format!("{HEAD}up.1 = {{ c''1 }}\n% The upbeat\nupPickup = {{ g'4 % the note itself\n}}\nup = {{ \\clef treble \\key c \\major \\time 4/4 \\partial 4 \\upPickup | \\up.1 | }}\n\\score {{ \\new Staff \\with {{ midiInstrument = \"flute\" }} \\up \\layout {{ }} \\midi {{ }} }}\n");
    order(
        &import(&pickup).expect("converts").text,
        &["The upbeat", "the note itself", "up.0 ="],
    );
    let after = format!("{HEAD}up = {{ \\clef treble \\key c \\major \\time 4/4 \\up.1 | }} % the tune\n\nup.1 = {{ c''1 }}\n\\score {{ \\new Staff \\with {{ midiInstrument = \"flute\" }} \\up \\layout {{ }} \\midi {{ }} }}\n");
    order(
        &import(&after).expect("converts").text,
        &["up.1 =", "% the tune", "up = {"],
    );
}
