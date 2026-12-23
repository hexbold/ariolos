//! The `%@instrument` annotation: the sound id above a part's `\new` in `\score` is that
//! part's `<instrument-sound>`; everything else in the export stays as it is.

use ariolos_musicxml::{export_request, export_source};

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\n\
    a = { \\clef treble \\time 4/4 c''1 }\n\
    b = { \\clef bass \\time 4/4 c1 }\n\
    c = { \\clef treble \\time 4/4 e'1 }\n\
    d = { \\clef bass \\time 4/4 g,1 }\n\
    kit = \\drummode { bd4 sn4 bd4 sn4 }\n\n";

/// A score whose `\score` block holds `lines`, one per line.
fn piece(lines: &[&str]) -> String {
    let mut out = format!("{HEAD}\\score {{\n");
    for line in lines {
        out.push_str("  ");
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("  \\layout {}\n  \\midi {}\n}\n");
    out
}

fn part(context: &str, name: &str, midi: &str, music: &str) -> String {
    format!(
        "\\new {context} \\with {{ instrumentName = \"{name}\" shortInstrumentName = \"{name}\" \
         midiInstrument = \"{midi}\" }} {music}"
    )
}

fn export(source: &str) -> (String, serde_json::Value) {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    let mut v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let xml = v["musicxml"].as_str().unwrap().to_string();
    (xml, v["srcmap"].take())
}

fn xml(source: &str) -> String {
    export(source).0
}

/// The text of the first `<tag>` inside `xml`.
fn text<'x>(xml: &'x str, tag: &str) -> Option<&'x str> {
    let open = format!("<{tag}>");
    let start = xml.find(&open)? + open.len();
    let len = xml[start..].find(&format!("</{tag}>"))?;
    Some(&xml[start..start + len])
}

fn score_parts(xml: &str) -> Vec<&str> {
    xml.match_indices("<score-part ")
        .map(|(i, _)| {
            let end = xml[i..].find("</score-part>").unwrap();
            &xml[i..i + end]
        })
        .collect()
}

/// The `<instrument-sound>` of each part's first `<score-instrument>`, in part order.
fn sounds(xml: &str) -> Vec<Option<&str>> {
    score_parts(xml)
        .into_iter()
        .map(|p| {
            let start = p.find("<score-instrument ")?;
            let end = p[start..].find("</score-instrument>")?;
            text(&p[start..start + end], "instrument-sound")
        })
        .collect()
}

/// The lines two documents of equal length differ in, as (left, right).
fn changed<'x>(left: &'x str, right: &'x str) -> Vec<(&'x str, &'x str)> {
    assert_eq!(left.lines().count(), right.lines().count());
    left.lines()
        .zip(right.lines())
        .filter(|(l, r)| l != r)
        .map(|(l, r)| (l.trim(), r.trim()))
        .collect()
}

/// The sound id the shared program table gives a `midiInstrument` name.
fn gm(name: &str) -> Option<&'static str> {
    ariolos_gm::PROGRAMS
        .iter()
        .find(|(n, _)| *n == name)
        .and_then(|(_, sound)| *sound)
}

/// The `<instrument-sound>` element of a `midiInstrument` name.
fn sound_line(name: &str) -> String {
    format!("<instrument-sound>{}</instrument-sound>", gm(name).unwrap())
}

fn flute() -> String {
    part("Staff", "Flute", "flute", "\\a")
}

fn clarinet() -> String {
    part("Staff", "Bass Clarinet", "clarinet", "\\b")
}

fn piano() -> String {
    "\\new PianoStaff \\with { instrumentName = \"Piano\" shortInstrumentName = \"Pno.\" \
     midiInstrument = \"acoustic grand\" } << \\new Staff \\c \\new Staff \\d >>"
        .to_string()
}

#[test]
fn bass_clarinet_replaces_the_sound_of_its_part_only() {
    let annotated = piece(&[
        "<<",
        &flute(),
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
    ]);
    let plain = piece(&[
        "<<",
        &flute(),
        "%-instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
    ]);
    let (with, with_map) = export(&annotated);
    let (without, without_map) = export(&plain);
    assert_eq!(
        sounds(&with),
        [gm("flute"), Some("wind.reed.clarinet.bass")]
    );
    assert_eq!(sounds(&without), [gm("flute"), gm("clarinet")]);
    // Names, MIDI program, notes and the source map are those of the plain clarinet.
    assert_eq!(
        changed(&with, &without),
        [(
            "<instrument-sound>wind.reed.clarinet.bass</instrument-sound>",
            sound_line("clarinet").as_str()
        )]
    );
    assert_eq!(with_map, without_map);
    let bass = score_parts(&with)[1];
    assert_eq!(text(bass, "part-name"), Some("Bass Clarinet"));
    assert_eq!(text(bass, "instrument-name"), Some("clarinet"));
    assert_eq!(text(bass, "midi-program"), Some("72"));
}

#[test]
fn bass_trombone() {
    let out = xml(&piece(&[
        "%@instrument brass.trombone.bass",
        &part("Staff", "Bass Trombone", "trombone", "\\b"),
    ]));
    assert_eq!(sounds(&out), [Some("brass.trombone.bass")]);
    assert_eq!(text(&out, "midi-program"), Some("58"));
}

#[test]
fn a_score_without_annotations_exports_as_before() {
    let lines = [
        "<<",
        &flute(),
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
    ];
    let removed: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !l.starts_with('%'))
        .collect();
    let comment = piece(&["<<", &flute(), "% the bass clarinet", &clarinet(), ">>"]);
    let (bare, _) = export(&piece(&removed));
    assert_eq!(bare, xml(&comment));
    // Removing the line changes one element of the annotated export and nothing else.
    let annotated = xml(&piece(&lines));
    assert_eq!(changed(&annotated, &bare).len(), 1);
    assert_eq!(sounds(&bare), [gm("flute"), gm("clarinet")]);
}

#[test]
fn a_piano_staff_is_one_part_between_annotated_parts() {
    let out = xml(&piece(&[
        "<<",
        "%@instrument wind.flutes.flute.alto",
        &flute(),
        &piano(),
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
    ]));
    assert_eq!(
        sounds(&out),
        [
            Some("wind.flutes.flute.alto"),
            gm("acoustic grand"),
            Some("wind.reed.clarinet.bass")
        ]
    );
}

#[test]
fn a_piano_staff_takes_an_annotation_and_its_inner_staves_do_not() {
    let inner = "\\new PianoStaff \\with { instrumentName = \"Celesta\" midiInstrument = \"celesta\" } <<\n\
        %@instrument keyboard.piano.upright\n\\new Staff \\c\n\
        %@instrument keyboard.piano.upright\n\\new Staff \\d\n>>";
    let out = xml(&piece(&[
        "<<",
        &flute(),
        "%@instrument keyboard.celesta",
        inner,
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
    ]));
    assert_eq!(
        sounds(&out),
        [
            gm("flute"),
            Some("keyboard.celesta"),
            Some("wind.reed.clarinet.bass")
        ]
    );
}

#[test]
fn an_annotation_above_a_drum_staff_is_ignored() {
    let drums = "\\new DrumStaff \\with { instrumentName = \"Drums\" } \\kit";
    let lines = |mark: &'static str| {
        piece(&[
            "<<",
            &flute(),
            mark,
            drums,
            "%@instrument wind.reed.clarinet.bass",
            &clarinet(),
            ">>",
        ])
    };
    let with = xml(&lines("%@instrument drum.bass-drum"));
    assert_eq!(with, xml(&lines("% the drums")));
    // The drum part still counts: the clarinet after it gets its own annotation.
    assert_eq!(sounds(&with)[2], Some("wind.reed.clarinet.bass"));
    assert!(score_parts(&with)[1].contains("<midi-unpitched>"));
}

#[test]
fn drum_notes_on_a_plain_staff_keep_their_instruments() {
    let lines = |mark: &'static str| {
        piece(&[
            mark,
            "\\new Staff \\with { instrumentName = \"Drums\" } \\kit",
        ])
    };
    let with = xml(&lines("%@instrument wind.reed.clarinet.bass"));
    assert!(with.contains("<midi-unpitched>"));
    assert_eq!(with, xml(&lines("% the drums")));
}

#[test]
fn a_malformed_annotation_is_ignored() {
    let lines = |mark: &str| piece(&["<<", &flute(), mark, &clarinet(), ">>"]);
    let plain = xml(&lines("% a comment"));
    for mark in [
        "%@instrument Wind.Reed.Clarinet.Bass",
        "%@instrument wind..clarinet",
        "%@instrument wind.reed.",
        "%@instrument .wind.reed",
        "%@instrument wind.reed_clarinet",
        "%@instrument wind.-reed",
        "%@instrument wind.reed.clarinet.bass solo",
        "%@instrument",
        "%@instrumentwind.reed.clarinet.bass",
        "%@ instrument wind.reed.clarinet.bass",
        "% @instrument wind.reed.clarinet.bass",
        "%@sound wind.reed.clarinet.bass",
        "%{@instrument wind.reed.clarinet.bass %}",
    ] {
        assert_eq!(xml(&lines(mark)), plain, "{mark}");
    }
}

#[test]
fn spacing_around_the_id_is_free() {
    let lines = |mark: &str| piece(&["<<", &flute(), mark, &clarinet(), ">>"]);
    for mark in [
        "%@instrument \t wind.reed.clarinet.bass",
        "%@instrument wind.reed.clarinet.bass \t ",
        "    %@instrument\twind.reed.clarinet.bass",
        "%@instrument pluck.guitar.12-string",
    ] {
        let id = mark.split_whitespace().last().unwrap();
        assert_eq!(sounds(&xml(&lines(mark)))[1], Some(id), "{mark}");
    }
}

#[test]
fn nested_groups_keep_the_part_order() {
    let out = xml(&piece(&[
        "<<",
        "\\new StaffGroup <<",
        "\\new StaffGroup <<",
        &flute(),
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
        "%@instrument wind.reed.contrabassoon",
        &part("Staff", "Contrabassoon", "bassoon", "\\d"),
        ">>",
        &piano(),
        "\\new ChoirStaff <<",
        "%@instrument voice.alto",
        &part("Staff", "Alto", "choir aahs", "\\c"),
        &part("Staff", "Bass", "choir aahs", "\\b"),
        ">>",
        ">>",
    ]));
    assert_eq!(
        sounds(&out),
        [
            gm("flute"),
            Some("wind.reed.clarinet.bass"),
            Some("wind.reed.contrabassoon"),
            gm("acoustic grand"),
            Some("voice.alto"),
            gm("choir aahs")
        ]
    );
    assert_eq!(out.matches("<part-group type=\"start\"").count(), 3);
}

#[test]
fn an_annotation_reaches_only_the_part_directly_below() {
    let plain = xml(&piece(&[
        "<<",
        "\\new StaffGroup <<",
        &flute(),
        &clarinet(),
        ">>",
        &piano(),
        ">>",
    ]));
    // Above a group, at the end of a group, and above the `<<` of the score.
    for lines in [
        vec![
            "<<",
            "%@instrument wind.flutes.flute.alto",
            "\\new StaffGroup <<",
        ],
        vec![
            "%@instrument wind.flutes.flute.alto",
            "<<",
            "\\new StaffGroup <<",
        ],
    ] {
        let mut all = lines.clone();
        let (f, c, p) = (flute(), clarinet(), piano());
        all.extend([f.as_str(), c.as_str(), ">>", p.as_str(), ">>"]);
        assert_eq!(xml(&piece(&all)), plain, "{lines:?}");
    }
    let trailing = piece(&[
        "<<",
        "\\new StaffGroup <<",
        &flute(),
        &clarinet(),
        "%@instrument keyboard.celesta",
        ">>",
        &piano(),
        ">>",
    ]);
    assert_eq!(xml(&trailing), plain);
}

#[test]
fn an_annotation_after_code_on_its_line_names_no_part() {
    let good = "%@instrument wind.flutes.flute.alto";
    let after_part = format!("{} %@instrument wind.reed.clarinet.bass", clarinet());
    // Between a context and its music the parser moves the comment above the context.
    let inside_part =
        "\\new Staff \\with { instrumentName = \"Bass Clarinet\" midiInstrument = \"clarinet\" } \
                       %@instrument wind.reed.clarinet.bass\n\\b";
    let lines = |line: &str| piece(&["<<", good, &flute(), line, &flute(), ">>"]);
    for line in [after_part.as_str(), inside_part] {
        let source = lines(line);
        let plain = source.replace("%@instrument", "%-instrument");
        // Malformed: neither the next part nor any other part of the score is named.
        assert_eq!(xml(&source), xml(&plain), "{line}");
    }
    let source = lines(&after_part);
    let parsed = ariolos_score::parse_detailed(&source).unwrap();
    let request = serde_json::json!({
        "model": serde_json::to_value(&parsed.score).unwrap(),
        "source": source,
        "positions": parsed.positions,
    });
    let from_model = export_request(request.to_string().as_bytes()).unwrap();
    assert_eq!(from_model, export_source(&source).unwrap());
    // The well-formed line alone is read, also first in the file and with CRLF line ends.
    let source = piece(&["<<", good, &flute(), &clarinet(), ">>"]);
    let read = [Some("wind.flutes.flute.alto"), gm("clarinet")];
    assert_eq!(sounds(&xml(&source)), read);
    assert_eq!(sounds(&xml(&format!("{good}\n{source}"))), read);
    assert_eq!(sounds(&xml(&source.replace('\n', "\r\n"))), read);
}

#[test]
fn a_function_between_a_piano_staff_and_its_staves_keeps_one_part() {
    let piano = |function: &str| {
        format!(
            "\\new PianoStaff \\with {{ instrumentName = \"Piano\" midiInstrument = \"acoustic grand\" }} \
             {function} <<\n% right hand\n\\new Staff \\c\n\\new Staff \\d\n>>"
        )
    };
    for function in ["\\unfoldRepeats", "\\transpose c c"] {
        let direct = piano(function);
        // Above a group the annotation names no part; the parts are still counted.
        let grouped = format!("\\new StaffGroup {direct}");
        let piano_sound = gm("acoustic grand").unwrap();
        for (staves, sound) in [(direct, "keyboard.celesta"), (grouped, piano_sound)] {
            let out = xml(&piece(&[
                "<<",
                "%@instrument wind.flutes.flute.alto",
                &flute(),
                "%@instrument keyboard.celesta",
                &staves,
                "%@instrument wind.reed.clarinet.bass",
                &clarinet(),
                ">>",
            ]));
            assert_eq!(
                sounds(&out),
                [
                    Some("wind.flutes.flute.alto"),
                    Some(sound),
                    Some("wind.reed.clarinet.bass")
                ],
                "{staves}"
            );
        }
    }
}

#[test]
fn continued_staves_in_a_piano_staff_keep_one_part() {
    let piano = "\\new PianoStaff \\with { instrumentName = \"Piano\" midiInstrument = \"acoustic grand\" } <<\n\
                 \\context Staff = \"up\" \\c\n\\context Staff = \"down\" \\d\n>>";
    let out = xml(&piece(&[
        "<<",
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        piano,
        ">>",
    ]));
    assert_eq!(
        sounds(&out),
        [Some("wind.reed.clarinet.bass"), gm("acoustic grand")]
    );
    // Outside a PianoStaff an unknown staff name may be a part the score does not spell.
    let lines = |mark: &'static str| {
        piece(&[
            "<<",
            mark,
            &clarinet(),
            "\\context Staff = \"elsewhere\" \\c",
            ">>",
        ])
    };
    assert_eq!(
        xml(&lines("%@instrument wind.reed.clarinet.bass")),
        xml(&lines("% low"))
    );
}

#[test]
fn comment_lines_may_stand_between_and_the_first_annotation_wins() {
    let out = xml(&piece(&[
        "<<",
        &flute(),
        "%@instrument wind.reed.clarinet.bass",
        "% doubles the cellos",
        "%@instrument wind.reed.clarinet.contrabass",
        "",
        &clarinet(),
        ">>",
    ]));
    assert_eq!(sounds(&out), [gm("flute"), Some("wind.reed.clarinet.bass")]);
}

#[test]
fn a_single_part_directly_in_the_score_block() {
    let out = xml(&piece(&[
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
    ]));
    assert_eq!(sounds(&out), [Some("wind.reed.clarinet.bass")]);
    // A block between the annotation and the part separates them.
    let source = format!(
        "{HEAD}\\score {{\n  %@instrument wind.reed.clarinet.bass\n  \\header {{ piece = \"I\" }}\n  {}\n  \\layout {{}}\n}}\n",
        clarinet()
    );
    let out = xml(&source);
    assert_eq!(sounds(&out), [gm("clarinet")]);
}

#[test]
fn a_sound_is_added_where_the_instrument_had_none() {
    // A name outside General MIDI has no sound of its own.
    let organ = part("Staff", "Organ", "pump organ", "\\a");
    let plain = xml(&piece(&["% organ", &organ]));
    assert_eq!(sounds(&plain), [None]);
    let with = xml(&piece(&["%@instrument keyboard.organ.rotary", &organ]));
    assert_eq!(sounds(&with), [Some("keyboard.organ.rotary")]);
    assert!(with.contains(
        "<instrument-name>pump organ</instrument-name>\n        <instrument-sound>keyboard.organ.rotary</instrument-sound>\n      </score-instrument>"
    ));
    let without_line: String = with
        .lines()
        .filter(|l| !l.contains("<instrument-sound>"))
        .flat_map(|l| [l, "\n"])
        .collect();
    assert_eq!(without_line, plain);
}

#[test]
fn a_named_part_without_a_midi_instrument_still_states_no_instrument() {
    let staff = "\\new Staff \\with { instrumentName = \"Bass Clarinet\" } \\b";
    let plain = xml(&piece(&["% low", staff]));
    assert!(!plain.contains("<score-instrument"));
    let with = xml(&piece(&["%@instrument wind.reed.clarinet.bass", staff]));
    assert_eq!(with, plain);
}

#[test]
fn only_the_starting_instrument_changes() {
    let music = "{ \\clef bass \\time 4/4 c1 \\set Staff.instrumentName = \"Bassoon\" \
                 \\set Staff.midiInstrument = \"bassoon\" d1 }";
    let staff = part("Staff", "Bass Clarinet", "clarinet", music);
    let plain = xml(&piece(&["% low", &staff]));
    let with = xml(&piece(&["%@instrument wind.reed.clarinet.bass", &staff]));
    assert_eq!(plain.matches("<score-instrument").count(), 2);
    assert_eq!(
        changed(&with, &plain),
        [(
            "<instrument-sound>wind.reed.clarinet.bass</instrument-sound>",
            sound_line("clarinet").as_str()
        )]
    );
    assert!(with.contains(&sound_line("bassoon")));
}

#[test]
fn a_part_the_score_block_does_not_spell_leaves_the_export_unchanged() {
    // Music outside a staff makes a part of its own, which shifts every part after it.
    let lines = |mark: &'static str| piece(&["<<", "{ c'1 }", mark, &clarinet(), ">>"]);
    let with = xml(&lines("%@instrument wind.reed.clarinet.bass"));
    assert_eq!(score_parts(&with).len(), 2);
    assert_eq!(with, xml(&lines("% low")));
}

#[test]
fn an_annotation_in_a_variable_is_not_read() {
    let lines = |mark: &str| {
        format!(
            "{HEAD}winds = <<\n  {}\n  {mark}\n  {}\n>>\n\n\\score {{\n  \\winds\n  \\layout {{}}\n}}\n",
            flute(),
            clarinet()
        )
    };
    let with = xml(&lines("%@instrument wind.reed.clarinet.bass"));
    assert_eq!(with, xml(&lines("% low")));
}

#[test]
fn the_model_path_reads_the_annotation_too() {
    let source = piece(&[
        "<<",
        "\\new StaffGroup <<",
        &flute(),
        "%@instrument wind.reed.clarinet.bass",
        &clarinet(),
        ">>",
        "%@instrument keyboard.celesta",
        &piano(),
        ">>",
    ]);
    let parsed = ariolos_score::parse_detailed(&source).unwrap();
    let request = serde_json::json!({
        "model": serde_json::to_value(&parsed.score).unwrap(),
        "source": source,
        "positions": parsed.positions,
    });
    let from_model = export_request(request.to_string().as_bytes()).unwrap();
    assert_eq!(from_model, export_source(&source).unwrap());
    let v: serde_json::Value = serde_json::from_str(&from_model).unwrap();
    assert_eq!(
        sounds(v["musicxml"].as_str().unwrap()),
        [
            gm("flute"),
            Some("wind.reed.clarinet.bass"),
            Some("keyboard.celesta")
        ]
    );
    // Without the source text the model alone carries the annotation.
    let bare = serde_json::json!({ "model": serde_json::to_value(&parsed.score).unwrap() });
    let out = export_request(bare.to_string().as_bytes()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        sounds(v["musicxml"].as_str().unwrap())[1],
        Some("wind.reed.clarinet.bass")
    );
}
