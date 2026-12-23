//! Notation details LilyPond engraves and consumers do not derive: key cancellation,
//! double sharps and restored naturals, cautionary parentheses, beat-structure beaming,
//! compressed rests only where every staff rests, cadenza measures, instrument changes, the
//! encoding's claims, the page and the title positions.

use ariolos_musicxml::export_source;

fn xml(source: &str) -> String {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

fn piece(score: &str) -> String {
    format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n{score}\n  \\layout {{}}\n}}\n"
    )
}

/// The text of every `<tag>` element, in document order.
fn texts(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(gt) = after.find('>') else { break };
        if !after.starts_with([' ', '>']) {
            rest = after;
            continue;
        }
        let body = &after[gt + 1..];
        let end = body.find(&close).unwrap_or(0);
        out.push(body[..end].to_string());
        rest = &body[end..];
    }
    out
}

/// The `<measure>` elements, in order.
fn measures(xml: &str) -> Vec<&str> {
    xml.split("<measure ").skip(1).collect()
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

#[test]
fn key_changes_cancel_what_the_new_key_drops() {
    let out = xml(&piece(
        "\\new Staff { \\key d \\major d'1 | \\key g \\major d'1 | \\key d \\major d'1 | \
         \\key bf \\major d'1 | \\key af \\major d'1 | \\key c \\major d'1 | \\key cs \\major d'1 | \
         \\key fs \\major d'1 }",
    ));
    // D -> G cancels C#; G -> D, Bb -> Ab and C -> C# keep every old alteration; Ab -> C
    // cancels all four flats; C# -> F# cancels B#. The value is the old key's fifths.
    assert_eq!(texts(&out, "cancel"), ["2", "2", "-4", "7"]);
    let ms = measures(&out);
    assert!(ms[1].contains("<cancel>2</cancel>"));
    assert!(!ms[2].contains("<cancel>"));
    assert!(ms[3].contains("<cancel>2</cancel>"));
    assert!(!ms[4].contains("<cancel>"));
    assert!(ms[5].contains("<cancel>-4</cancel>"));
    assert!(!ms[6].contains("<cancel>"));
}

#[test]
fn a_key_change_inside_a_measure_cancels_too() {
    let out = xml(&piece(
        "\\new Staff { \\key g \\major g'2 \\key f \\major f'2 }",
    ));
    assert_eq!(texts(&out, "cancel"), ["1"]);
    // <cancel> comes before <fifths>.
    assert!(out.contains("<cancel>1</cancel>\n") && out.find("<cancel>") < out.rfind("<fifths>"));
}

#[test]
fn double_sharps_and_restored_singles() {
    let out = xml(&piece(
        "\\new Staff { \\key gs \\minor fss''4 fs''4 fss''4 f''4 | eff''4 ef''4 e''4 ef''4 }",
    ));
    assert_eq!(
        texts(&out, "accidental"),
        [
            "double-sharp",
            "natural-sharp",
            "double-sharp",
            "natural",
            "flat-flat",
            "natural-flat",
            "natural",
            "flat"
        ]
    );
}

#[test]
fn cautionary_accidentals_print_in_parentheses() {
    let out = xml(&piece("\\new Staff { fs'4 f'?4 f'!4 g'4 }"));
    assert!(out.contains("<accidental cautionary=\"yes\" parentheses=\"yes\">natural</accidental>"));
    assert_eq!(count(&out, "parentheses=\"yes\""), 1);
}

#[test]
fn the_time_beat_structure_groups_beams() {
    let out = xml(&piece(
        "\\new Staff { \\time 2,3,2 7/8 c'8 c' c' c' c' c' c' | \\time 7/8 c'8 c' c' c' c' c' c' | \
         \\time 3,2,2 7/8 c'8 c' c' c' c' c' c' }",
    ));
    let ms = measures(&out);
    let beams = |m: &str| -> Vec<String> {
        texts(m, "beam")
            .iter()
            .map(|b| b[..1].to_string())
            .collect()
    };
    assert_eq!(beams(ms[0]), ["b", "e", "b", "c", "e", "b", "e"]);
    // A plain \time restores the meter's own grouping: 7/8 groups as 2+2+3.
    assert_eq!(beams(ms[1]), ["b", "e", "b", "e", "b", "c", "e"]);
    assert_eq!(beams(ms[2]), ["b", "c", "e", "b", "e", "b", "e"]);
}

#[test]
fn set_timing_beat_structure_and_exceptions() {
    let out = xml(&piece(
        "\\new Staff { \\time 4/4 \\set Timing.beatStructure = #'(1 1 1 1) c'8 c' c' c' c' c' c' c' | \
         \\set Timing.beamExceptions = #'() c'8 c' c' c' c' c' c' c' }",
    ));
    let ms = measures(&out);
    // The 4/4 eighth exception still groups by half measure until it is cleared.
    assert_eq!(count(ms[0], ">begin<"), 2);
    assert_eq!(count(ms[1], ">begin<"), 4);
}

#[test]
fn set_timing_beat_structure_list_in_seven_eight() {
    let out = xml(&piece(
        "\\new Staff { \\time 7/8 \\set Timing.beatStructure = #'(3 2 2) c'8 c' c' c' c' c' c' }",
    ));
    assert_eq!(count(&out, ">begin<"), 3);
    assert_eq!(count(&out, ">end<"), 3);
}

#[test]
fn rests_compress_only_where_every_staff_rests() {
    let out = xml(&piece(
        "<< \\new Staff { \\compressEmptyMeasures R1*4 | c'1 | R1*2 | R1*2 }\n\
         \\new Staff { c'1 | c'1 | R1*2 | c'1 | R1*2 | r1 }\n\
         \\new Staff { R1*4 | c'1 | R1*2 | R1 | R1 } >>",
    ));
    // LilyPond (MultiMeasureRest measure-count): bars 3-4 and 6-7 compress to 2 in every
    // staff; the rest stay single bars.
    assert_eq!(texts(&out, "multiple-rest"), ["2", "2", "2", "2", "2", "2"]);
    for part in out.split("<part id=").skip(1) {
        let ms = measures(part);
        assert!(ms[2].contains("<multiple-rest>2</multiple-rest>"));
        assert!(ms[5].contains("<multiple-rest>2</multiple-rest>"));
    }
}

#[test]
fn a_new_rest_in_another_staff_splits_the_compressed_span() {
    let out = xml(&piece(
        "<< \\new Staff { \\compressEmptyMeasures R1*4 | c'1 }\n\
         \\new Staff { R1*2 | R1*2 | c'1 } >>",
    ));
    assert_eq!(texts(&out, "multiple-rest"), ["2", "2", "2", "2"]);
}

#[test]
fn a_cadenza_is_one_measure_outside_the_meter() {
    let out = xml(&piece(
        "\\new Staff { \\time 4/4 c''4 e'' g'' c''' | \\cadenzaOn c'''8 b'' a'' g'' f'' e'' d'' \
         \\cadenzaOff \\bar \"|\" c''1 \\bar \"|.\" }",
    ));
    let ms = measures(&out);
    assert_eq!(ms.len(), 3);
    assert_eq!(count(ms[1], "<note"), 7);
    assert_eq!(count(&out, "<tie "), 0);
    assert_eq!(count(&out, "<rest"), 0);
    assert_eq!(count(&out, "<time"), 1);
    // No automatic beams inside a cadenza (its measure position stands still).
    assert_eq!(count(ms[1], "<beam"), 0);
    assert_eq!(count(ms[2], "<note"), 1);
    assert!(ms[2].contains("<type>whole</type>"));
    // Cadenza time does not count, so the bar after it is still bar 2 (LilyPond prints "(2)").
    assert!(
        ms[1].starts_with("number=\"2\"") && ms[2].starts_with("number=\"2\" implicit=\"yes\""),
        "{}",
        &ms[2][..40]
    );
}

#[test]
fn a_cadenza_inside_a_bar_extends_it() {
    let out = xml(&piece(
        "\\new Staff { \\time 4/4 c''2 \\cadenzaOn d''16 e'' f'' g'' \\cadenzaOff c''8 d'' e'' f'' | c''1 }",
    ));
    let ms = measures(&out);
    assert_eq!(ms.len(), 2);
    assert_eq!(count(ms[0], "<note"), 9);
    // After the cadenza the eighths beam as on beats 3-4 of 4/4.
    assert_eq!(count(ms[0], ">begin<"), 1);
    assert_eq!(count(&out, "<tie "), 0);
}

#[test]
fn a_bar_line_inside_a_cadenza_splits_it() {
    let out = xml(&piece(
        "\\new Staff { \\time 4/4 c''1 | \\cadenzaOn c''4 d'' e'' \\bar \"|\" f'' g'' \
         \\cadenzaOff \\bar \"|\" c''1 }",
    ));
    let ms = measures(&out);
    assert_eq!(ms.len(), 4);
    assert_eq!(count(ms[1], "<note"), 3);
    assert_eq!(count(ms[2], "<note"), 2);
    assert_eq!(count(ms[3], "<note"), 1);
}

#[test]
fn every_staff_shares_the_cadenza_measure() {
    let out = xml(&piece(
        "<< \\new Staff { c''1 | \\cadenzaOn c''8 d'' e'' f'' g'' a'' b'' c''' d''' \\cadenzaOff \\bar \"|\" c''1 }\n\
         \\new Staff { c'1 | \\cadenzaOn s1 s8 \\cadenzaOff \\bar \"|\" g1 } >>",
    ));
    for part in out.split("<part id=").skip(1) {
        assert_eq!(measures(part).len(), 3);
    }
    assert_eq!(count(&out, "<tie "), 0);
}

#[test]
fn an_instrument_change_adds_a_score_instrument_and_a_program_change() {
    let out = xml(&piece(
        "\\new Staff \\with { instrumentName = \"Flute\" midiInstrument = \"flute\" } { \
         d''1 | r1 | \\set Staff.instrumentName = \"Piccolo\" \\set Staff.midiInstrument = \"piccolo\" \
         \\transposition c'' g''1 | a''1 }",
    ));
    assert_eq!(texts(&out, "part-name"), ["Flute"]);
    assert_eq!(texts(&out, "instrument-name"), ["flute", "Piccolo"]);
    let ms = measures(&out);
    assert!(ms[2].contains("<sound>"));
    assert!(ms[2].contains("<midi-instrument id=\"P1-I2\">"));
    assert_eq!(count(&out, "<sound>"), 1);
    // Every note names its instrument; the program in the part list is the flute's first.
    assert_eq!(count(ms[0], "<instrument id=\"P1-I1\"/>"), 1);
    assert_eq!(count(ms[3], "<instrument id=\"P1-I2\"/>"), 1);
    assert_eq!(texts(&out, "midi-program"), ["74", "73", "73"]);
    // Both instruments play on the part's channel.
    assert_eq!(texts(&out, "midi-channel"), ["1", "1"]);
}

#[test]
fn a_changed_name_with_the_same_sound_keeps_the_program() {
    let out = xml(&piece(
        "\\new Staff \\with { instrumentName = \"Clarinet in Bb\" midiInstrument = \"clarinet\" } { \
         c''1 | \\set Staff.instrumentName = \"Clarinet in A\" c''1 }",
    ));
    assert_eq!(
        texts(&out, "instrument-name"),
        ["clarinet", "Clarinet in A"]
    );
    assert_eq!(texts(&out, "midi-program"), ["72", "72", "72"]);
}

#[test]
fn many_parts_take_the_channels_and_ports_the_midi_plays_them_on() {
    let names = [
        "piccolo",
        "flute",
        "flute",
        "oboe",
        "oboe",
        "clarinet",
        "clarinet",
        "bassoon",
        "bassoon",
        "french horn",
        "french horn",
        "trumpet",
        "trumpet",
        "trombone",
        "tuba",
        "timpani",
        "violin",
        "violin",
        "viola",
        "cello",
    ];
    let staves: Vec<String> = names
        .iter()
        .map(|m| format!("\\new Staff \\with {{ midiInstrument = \"{m}\" }} {{ c'1 }}"))
        .collect();
    let out = xml(&piece(&format!("<< {} >>", staves.join("\n"))));
    assert_eq!(texts(&out, "midi-program").len(), names.len());
    // The first 15 parts take the melodic channels in turn; then a part shares the channel
    // of an earlier part with its program (the second violin the first one's), else the next
    // in turn, on a port of its own.
    assert_eq!(
        texts(&out, "midi-channel"),
        [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "11", "12", "13", "14", "15", "16", "1",
            "2", "2", "4", "5"
        ]
    );
    let devices: Vec<&str> = out
        .split("<midi-device ")
        .skip(1)
        .map(|d| &d[..d.find("/>").unwrap()])
        .collect();
    assert_eq!(
        devices,
        [
            "id=\"P16-I1\" port=\"2\"",
            "id=\"P17-I1\" port=\"2\"",
            "id=\"P18-I1\" port=\"3\"",
            "id=\"P19-I1\" port=\"2\"",
            "id=\"P20-I1\" port=\"2\"",
        ]
    );
}

// The expectations below were checked against LilyPond 2.26's engraved grobs (Accidental,
// Beam and MultiMeasureRest probes) for these exact sources.

#[test]
fn heads_sounding_together_are_judged_before_the_first_of_them_sets_the_state() {
    let out = xml(&piece(
        "\\new Staff { <c' cs'>4 c' cs' c' | <cs' c'>4 cs' cs' c' | <fs'' fss''>2 <f'' fs''>2 | \
         << { c''4 cs'' c'' cs'' } \\\\ { cs''2 c''2 } >> }",
    ));
    assert_eq!(
        texts(&out, "accidental"),
        [
            // <c' cs'>: c' (written first) sets the state, so c' prints nothing after it.
            "sharp",
            "sharp",
            "natural",
            // <cs' c'>: no natural on c' in the chord, cs' sets the state.
            "sharp",
            "natural",
            // <fs'' fss''>: both against the bar's start; fs'' stays in force.
            "sharp",
            "double-sharp",
            "natural",
            // Two voices: the upper voice's c'' sets the state at beat 1.
            "sharp",
            "natural",
            "sharp",
            "sharp",
            "natural",
        ]
    );
}

#[test]
fn forced_and_cautionary_signs_print_on_tied_notes() {
    let out = xml(&piece(
        "\\new Staff { cs'2~ cs'!2 | cs'1~ | cs'!2 cs'2 | cs'1~ | cs'?2 c'2 }",
    ));
    assert_eq!(
        texts(&out, "accidental"),
        ["sharp", "sharp", "sharp", "sharp", "sharp", "sharp", "natural"]
    );
    assert_eq!(count(&out, "parentheses=\"yes\""), 1);
}

#[test]
fn omitted_accidentals_are_not_written_but_still_count() {
    let out = xml(&piece(
        "\\new Staff { <c' \\tweak Accidental.stencil ##f cs' e'>4 cs' c' cs' | \
         \\once \\omit Accidental cs'4 cs' c' cs' | \
         \\omit Accidental cs'4 c' \\undo \\omit Accidental cs'4 c' | \
         \\override Accidental.stencil = ##f cs'4 \\revert Accidental.stencil c'4 cs' c' }",
    ));
    assert_eq!(
        texts(&out, "accidental"),
        [
            "sharp", "natural", "sharp", // the chord's c' sets the state
            "natural", "sharp", // the hidden sharp is in force
            "sharp", "natural", // c' hidden, the state is natural
            "natural", "sharp", "natural",
        ]
    );
}

#[test]
fn extra_natural_off_drops_the_natural_before_a_lesser_alteration() {
    let bar = "fss'4 fs' fss' fs'";
    let out = xml(&piece(&format!(
        "<< \\new Staff {{ {bar} | \\set Score.extraNatural = ##f {bar} | \
         \\set Score.extraNatural = ##t {bar} | {bar} }}\n\
         \\new Staff {{ \\set Staff.extraNatural = ##f {bar} | {bar} | {bar} | \
         \\unset Staff.extraNatural {bar} }} >>"
    )));
    let on = [
        "double-sharp",
        "natural-sharp",
        "double-sharp",
        "natural-sharp",
    ];
    let off = ["double-sharp", "sharp", "double-sharp", "sharp"];
    // The staff's own setting shadows the score's until it is unset.
    let want: Vec<&str> = [on, off, on, on, off, off, off, on].concat();
    assert_eq!(texts(&out, "accidental"), want);
}

#[test]
fn set_beat_structure_as_a_comma_list_and_base_moment() {
    let out = xml(&piece(
        "\\new Staff { \\time 6/8 \\set Timing.beatStructure = 2,2,2 c'8 c' c' c' c' c' | \
         \\time 2/4 \\set Timing.baseMoment = #(ly:make-moment 1/8) \
         \\set Timing.beatStructure = 1,3 c'8 c' c' c' }",
    ));
    let ms = measures(&out);
    assert_eq!(
        texts(ms[0], "beam"),
        ["begin", "end", "begin", "end", "begin", "end"]
    );
    // 1 + 3 eighths: the first stays unbeamed.
    assert_eq!(texts(ms[1], "beam"), ["begin", "continue", "end"]);
}

#[test]
fn a_rest_ending_before_a_spacer_splits_compression_and_spacer_staves_get_none() {
    let out = xml(&piece(
        "<< \\new Staff { \\compressEmptyMeasures R1*3 | R1*4 | R1*2 | c'1 }\n\
         \\new PianoStaff << \\new Staff { R1 \\skip 1 R1 | R1*4 | R1*2 | c'1 } \
         \\new Staff { s1*3 | s1*4 | R1*2 | c1 } >>\n\
         \\new Staff { s1*3 | R1*4 | s1*2 | c'1 } >>",
    ));
    let parts: Vec<&str> = out.split("<part id=").skip(1).collect();
    // Bars 1-3: a rest in the piano's upper staff ends where a spacer follows: no compression.
    for p in &parts {
        let ms = measures(p);
        assert!(ms[..3].iter().all(|m| !m.contains("multiple-rest")));
    }
    assert!(measures(parts[0])[3].contains("<multiple-rest>4</multiple-rest>"));
    // The piano's lower staff only skips: the compressed rest is the upper staff's.
    assert!(measures(parts[1])[3]
        .contains("<measure-style number=\"1\">\n          <multiple-rest>4</multiple-rest>"));
    assert!(measures(parts[1])[7]
        .contains("<measure-style>\n          <multiple-rest>2</multiple-rest>"));
    assert!(measures(parts[2])[3].contains("<multiple-rest>4</multiple-rest>"));
    assert!(!parts[2].contains("<multiple-rest>2"));
    assert_eq!(count(&out, "<multiple-rest>"), 5);
}

#[test]
fn an_instrument_set_in_a_voice_changes_nothing() {
    let out = xml(&piece(
        "\\new Staff \\with { midiInstrument = \"flute\" } { c''1 | \\set midiInstrument = \"piccolo\" \
         \\set instrumentName = \"Piccolo\" c''1 }",
    ));
    assert_eq!(texts(&out, "instrument-name"), ["flute"]);
    assert_eq!(count(&out, "<sound>"), 0);
}

#[test]
fn beam_exceptions_as_an_alist_and_from_the_music_function() {
    let out = xml(&piece(
        "\\new Staff { \\time 4/4 \
         \\set Timing.beamExceptions = #'((end . (((1 . 8) . (3 3 2)) ((1 . 16) . (4 4 4 4))))) \
         c'8 c' c' c' c' c' c' c' | c'16 c' c' c' c' c' c' c' c' c' c' c' c' c' c' c' | \
         \\time 3/4 \\set Timing.beamExceptions = \\beamExceptions { 8[ 8 8] 8[ 8 8] } \
         c'8 c' c' c' c' c' }",
    ));
    let ms = measures(&out);
    let short = |m: &str| -> Vec<String> {
        texts(m, "beam")
            .iter()
            .map(|b| b[..1].to_string())
            .collect()
    };
    assert_eq!(short(ms[0]), ["b", "c", "e", "b", "c", "e", "b", "e"]);
    // Sixteenths in fours (each primary beam begins once per group).
    assert_eq!(count(ms[1], "<beam number=\"1\">begin"), 4);
    assert_eq!(count(ms[1], "<beam number=\"1\">end"), 4);
    assert_eq!(short(ms[2]), ["b", "c", "e", "b", "c", "e"]);
    // The function's music is its argument: no notes of its own.
    assert_eq!(ms.len(), 3);
    assert_eq!(count(ms[2], "<note"), 6);
}

#[test]
fn a_tweak_hides_the_next_note_sign_only() {
    let out = xml(&piece(
        "\\new Staff { \\tweak Accidental.stencil ##f cs'4 cs' c' cs' | \
         \\tweak color #red cs'4 c' cs' c' }",
    ));
    assert_eq!(
        texts(&out, "accidental"),
        ["natural", "sharp", "sharp", "natural", "sharp", "natural"]
    );
}

#[test]
fn the_encoding_claims_accidentals_and_beams_only() {
    let out = xml(&piece("\\new Staff { c'8 d' e'4 fs'2 }"));
    let encoding = &out[out.find("<encoding>").unwrap()..out.find("</encoding>").unwrap()];
    assert_eq!(
        encoding.matches("<supports ").collect::<Vec<_>>().len(),
        2,
        "{encoding}"
    );
    assert!(encoding.contains("<supports element=\"accidental\" type=\"yes\"/>"));
    assert!(encoding.contains("<supports element=\"beam\" type=\"yes\"/>"));
    // Stems and breaks are written only where LilyPond forces them: not claimed.
    assert!(!encoding.contains("\"stem\"") && !encoding.contains("\"print\""));
}

#[test]
fn the_page_and_the_titles_stand_where_lilypond_prints_them() {
    let out = xml(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\header {\n  title = \"T\"\n  \
         subtitle = \"S\"\n  subsubtitle = \"SS\"\n  composer = \"C\"\n  arranger = \"A\"\n  \
         poet = \"P\"\n  piece = \"I.\"\n  tagline = ##f\n}\n\\score {\n\\new Staff { c'1 }\n  \
         \\layout {}\n}\n",
    );
    // LilyPond's default staff (7 mm = 40 tenths) on A4 with 10 mm margins, before the
    // credits.
    let defaults = &out[out.find("<defaults>").unwrap()..out.find("</defaults>").unwrap()];
    assert!(out.find("</identification>") < out.find("<defaults>"));
    assert!(out.find("</defaults>") < out.find("<credit "));
    assert_eq!(texts(defaults, "millimeters"), ["7"]);
    assert_eq!(texts(defaults, "tenths"), ["40"]);
    assert_eq!(texts(defaults, "page-height"), ["1697.14"]);
    assert_eq!(texts(defaults, "page-width"), ["1200"]);
    assert_eq!(texts(defaults, "left-margin"), ["57.14"]);
    assert!(defaults.contains("<page-margins type=\"both\">"));
    let words: Vec<String> = out
        .split("<credit-words ")
        .skip(1)
        .map(|c| c[..c.find("</credit-words>").unwrap()].to_string())
        .collect();
    assert_eq!(
        words,
        [
            "default-x=\"600\" default-y=\"1640\" font-size=\"22\" justify=\"center\" valign=\"top\">T",
            "default-x=\"600\" default-y=\"1600\" font-size=\"12\" justify=\"center\" valign=\"top\">S",
            "default-x=\"600\" default-y=\"1576\" font-size=\"12\" justify=\"center\" valign=\"top\">SS",
            "default-x=\"1142.86\" default-y=\"1560\" font-size=\"12\" justify=\"right\" valign=\"top\">C",
            "default-x=\"1142.86\" default-y=\"1530\" font-size=\"12\" justify=\"right\" valign=\"top\">A",
            "default-x=\"57.14\" default-y=\"1560\" font-size=\"12\" justify=\"left\" valign=\"top\">P",
            "default-x=\"57.14\" default-y=\"1530\" font-size=\"12\" justify=\"left\" valign=\"top\">I.",
        ]
    );
}
