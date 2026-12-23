//! Start/stop pairs and measures as LilyPond engraves them: span numbers given per part in
//! document order (slurs, tuplets, trill lines, octave shifts, dashes), slurs a sloppy source
//! opens twice, closes without opening or leaves open, slurs with spanner ids and slurs at a
//! voice branch, tuplet brackets that end before a spacer, chained glissandi, trill lines
//! ended on spacers or left open, a pedal pressed again while down or released while up,
//! octave shifts per staff, duration multipliers, text crescendos, text spans and hairpins
//! with terminators LilyPond ignores, clefs of cross-staff voices and restated clefs, a part
//! that ends early, and bar lines in and after a cadenza.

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

fn piano(upper: &str, lower: &str) -> String {
    xml(&piece(&format!(
        "\\new PianoStaff << \\new Staff = \"upper\" {{ {upper} }} \\new Staff = \"lower\" {{ {lower} }} >>"
    )))
}

fn staff(music: &str) -> String {
    xml(&piece(&format!("\\new Staff {{ {music} }}")))
}

/// The value of attribute `name` in a start tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    Some(&tag[i..i + tag[i..].find('"')?])
}

/// The start tags of every `tag` element, in document order.
fn tags<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    xml.match_indices(&open)
        .filter(|(i, _)| xml[i + open.len()..].starts_with([' ', '>', '/']))
        .map(|(i, _)| &xml[i..=i + xml[i..].find('>').unwrap()])
        .collect()
}

/// The `<measure>` elements, in order.
fn measures(xml: &str) -> Vec<&str> {
    xml.split("<measure ").skip(1).collect()
}

/// (type, number) of every `tag` in document order.
fn spans(xml: &str, tag: &str) -> Vec<(String, u32)> {
    tags(xml, tag)
        .into_iter()
        .map(|t| {
            let ty = attr(t, "type").unwrap_or("").to_string();
            let n = attr(t, "number").map_or(1, |n| n.parse().unwrap());
            (ty, n)
        })
        .collect()
}

/// Pairs `tag` per part as MusicXML defines numbers: a start needs its number free in
/// document order, a stop needs it open; every start stops.
#[track_caller]
fn balanced(xml: &str, tag: &str, start: &[&str]) {
    for part in xml.split("<part id=").skip(1) {
        let mut open: Vec<u32> = Vec::new();
        for (ty, n) in spans(part, tag) {
            if start.contains(&ty.as_str()) {
                assert!(!open.contains(&n), "{tag} {n} starts while open: {part}");
                open.push(n);
            } else if ty == "stop" {
                let i = open.iter().position(|o| *o == n);
                assert!(i.is_some(), "{tag} {n} stops but none is open: {part}");
                open.remove(i.unwrap());
            }
        }
        assert!(open.is_empty(), "{tag} {open:?} never stop");
    }
}

#[test]
fn slurs_of_two_voices_take_numbers_in_document_order() {
    // Voice 1 leaves its slur open across the bar line while voice 2, written after it,
    // slurs inside the bar; LilyPond prints all four.
    let out = xml(&piece(
        "\\new Staff << { c''2 d''( | e''2) f'' } \\\\ { c'4( d') e'( f') | g'4( a') b'2 } >>",
    ));
    balanced(&out, "slur", &["start"]);
    assert_eq!(tags(&out, "slur").len(), 8);
    let m1 = measures(&out)[0];
    assert_eq!(spans(m1, "slur")[0], ("start".to_string(), 1));
    assert!(spans(m1, "slur")[1..].iter().all(|(_, n)| *n == 2), "{m1}");
    // The same over the two staves of a piano.
    let out = piano(
        "c''2 d''( | e''2) f''",
        "\\clef bass c4( d) e( f) | g( a) b2",
    );
    balanced(&out, "slur", &["start"]);
    assert_eq!(tags(&out, "slur").len(), 8);
}

#[test]
fn a_second_open_slur_is_ignored_and_the_close_ends_the_first() {
    // LilyPond: "already have slur"; one slur from G4 to the B4 that closes.
    let out = staff("\\time 3/4 g'2.( | b'8( d'' g'' fs'' d'' b') | g'2. |");
    assert_eq!(
        spans(&out, "slur"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    let m2 = measures(&out)[1];
    let stop = m2.find("<slur type=\"stop\"").unwrap();
    let note = &m2[m2[..stop].rfind("<note").unwrap()..stop];
    assert!(note.contains("<step>B</step>"), "{note}");
    // Phrasing slurs alike.
    let out = staff("c''2\\( d''\\( | e''2\\) f'' |");
    assert_eq!(
        spans(&out, "slur"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
}

#[test]
fn a_slur_still_open_at_the_end_is_left_out() {
    // LilyPond: "unterminated slur", not printed.
    let out = staff("c''2( b'2) | c''2( bf'2");
    assert_eq!(
        spans(&out, "slur"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    assert!(!measures(&out)[1].contains("<slur"));
}

#[test]
fn a_close_without_an_open_slur_is_left_out() {
    // LilyPond: "cannot end slur"; only the lower voice's slur prints.
    let out = xml(&piece(
        "\\new Staff << { s4 b'2 <ef' bf'>4) } \\\\ { ef'4( g' bf' ef'') } >>",
    ));
    assert_eq!(
        spans(&out, "slur"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    balanced(&out, "slur", &["start"]);
}

#[test]
fn tuplets_of_two_staves_take_numbers_in_document_order() {
    // The lower staff's duplet runs over the bar line while the upper staff starts its own.
    let out = piano(
        "\\time 3/4 c''2. | \\tuplet 2/3 { d''4 e'' } | c''2.",
        "\\time 3/4 \\clef bass \\tuplet 2/3 { c4 d e f } | g2.",
    );
    balanced(&out, "tuplet", &["start"]);
    assert_eq!(tags(&out, "tuplet").len(), 4);
    let m2 = measures(&out)[1];
    assert_eq!(
        spans(m2, "tuplet"),
        [("start".into(), 2), ("stop".into(), 2), ("stop".into(), 1)]
    );
}

#[test]
fn a_tuplet_bracket_ends_on_its_last_note_not_on_a_spacer() {
    // LilyPond's bracket runs from c' to d'; the spacer after them is a <forward>.
    let out = xml(&piece(
        "\\new Staff << { c''4 d'' e'' f'' | g''1 } \\\\ { r2 \\tuplet 3/2 { c'4 d' s4 } | c'1 } >>",
    ));
    balanced(&out, "tuplet", &["start"]);
    let m1 = measures(&out)[0];
    let stop = m1.find("<tuplet type=\"stop\"").unwrap();
    let note = &m1[m1[..stop].rfind("<note").unwrap()..stop];
    assert!(note.contains("<step>D</step>"), "{note}");
}

#[test]
fn trill_lines_of_two_staves_take_numbers_in_document_order() {
    let out = piano(
        "\\time 12/8 b'2.\\startTrillSpan c''16\\stopTrillSpan g' e' d' e' g' c' e' g' bf' a' g' | cs''2.\\startTrillSpan d''2.\\stopTrillSpan",
        "\\time 12/8 \\clef bass f16 d b, a, b, d g, b, d f e d e2.\\startTrillSpan | g2.\\stopTrillSpan f2.",
    );
    balanced(&out, "wavy-line", &["start"]);
    assert_eq!(tags(&out, "wavy-line").len(), 6);
    assert!(spans(&out, "wavy-line").iter().any(|(_, n)| *n == 2));
}

#[test]
fn octave_shifts_of_two_staves_take_numbers_in_document_order() {
    let out = piano(
        "c''1 | \\ottava #2 c''''1 \\ottava #0 | c''1",
        "\\clef bass \\ottava #-1 c,1 \\ottava #0 | c1 | c1",
    );
    balanced(&out, "octave-shift", &["up", "down"]);
    // The lower 8vb ends at the start of bar 2, written after the upper 15ma starts there.
    assert_eq!(
        spans(&out, "octave-shift"),
        [
            ("up".into(), 1),
            ("down".into(), 2),
            ("stop".into(), 1),
            ("stop".into(), 2)
        ]
    );
    // `\ottava #0` with no shift open prints nothing.
    let out = staff("\\ottava #0 c''1 | \\ottava #1 c''''1 \\ottava #0 |");
    assert_eq!(spans(&out, "octave-shift").len(), 2);
}

#[test]
fn a_pedal_pressed_again_while_down_ends_the_open_one_without_a_sign() {
    // LilyPond prints "Ped." at each press and no release between them.
    // `\sustainOn` and the markup glyphs of older sources.
    for music in [
        "\\clef bass e,4\\sustainOn g4\\sustainOff e,4\\sustainOn g4 | f,4\\sustainOn g4\\sustainOff c2",
        "\\clef bass e,4\\ped g4\\pes e,4\\ped g4 | f,4\\ped g4\\pes c2",
    ] {
        let out = xml(&format!(
            "\\version \"2.24.0\"\n\\language \"english\"\n\
             ped = _\\markup {{ \\musicglyph \"pedal.Ped\" }}\n\
             pes = _\\markup {{ \\musicglyph \"pedal.*\" }}\n\
             \\score {{ \\new Staff {{ {music} }} \\layout {{}} }}\n"
        ));
        balanced(&out, "pedal", &["start"]);
        let m2 = measures(&out)[1];
        assert_eq!(
            tags(m2, "pedal"),
            [
                "<pedal type=\"stop\" sign=\"no\"/>",
                "<pedal type=\"start\"/>",
                "<pedal type=\"stop\"/>"
            ],
            "{music}"
        );
    }
}

#[test]
fn a_duration_multiplier_prints_the_written_value_with_its_share() {
    let out = staff(
        "\\time 4/4 cs''8.*5/6 b'32 as' gs' fs'4. r16 fs''16 r4 | ef'8 r r4*3/4 af'16~ af'2 | \
         d'8 e'8 <f' b'>8*1/2 g'16~ g'8 a'4 a' | \\time 9/8 a''2. \\bar \"|.\" s1*3/8",
    );
    let ms = measures(&out);
    // A dotted eighth lasting 5/6 of its value.
    let first = &ms[0][ms[0].find("<note").unwrap()..];
    let first = &first[..first.find("</note>").unwrap()];
    assert!(
        first.contains("<type>eighth</type>") && first.contains("<dot/>"),
        "{first}"
    );
    assert!(
        first.contains("<actual-notes>6</actual-notes>")
            && first.contains("<normal-notes>5</normal-notes>"),
        "{first}"
    );
    assert!(!first.contains("<tuplet"), "{first}");
    // The quarter rest lasting 3/4 of its value, and both notes of the eighth chord.
    assert_eq!(tags(&out, "time-modification").len(), 4);
    // The spacer completing the last bar is a hidden rest of its own length.
    let hidden = &ms[3][ms[3].find("print-object=\"no\"").unwrap()..];
    assert!(
        hidden.contains("<type>quarter</type>") && hidden.contains("<dot/>"),
        "{hidden}"
    );
}

#[test]
fn a_text_crescendo_starts_its_dashes_with_its_words() {
    let out = staff("c''2\\p e''2\\cresc | g''2\\> f''2 | e''1\\!");
    let m1 = measures(&out)[0];
    let e = m1.find("<step>E</step>").unwrap();
    assert!(m1[..e].contains("<dashes type=\"start\"/>"), "{m1}");
    assert!(m1[..e].contains(">cresc.</words>"), "{m1}");
    assert!(measures(&out)[1].contains("<dashes type=\"stop\"/>"));
}

#[test]
fn a_hairpin_ended_on_its_own_note_runs_to_the_next_terminator() {
    // LilyPond ignores the `\!` on D; the next one, on A, ends the diminuendo.
    let out = staff("\\time 3/4 d'4\\>\\! a4\\! a8\\< b8 | c'2.\\!");
    let m1 = measures(&out)[0];
    let d = m1.find("<step>D</step>").unwrap();
    let a = m1.find("<step>A</step>").unwrap();
    assert!(m1[..d].contains("<wedge type=\"diminuendo\"/>"), "{m1}");
    assert!(m1[d..a].contains("<wedge type=\"stop\"/>"), "{m1}");
}

#[test]
fn a_part_that_ends_early_lasts_the_measure_the_others_fill() {
    let out = xml(&piece(
        "<< \\new Staff { c''4 d'' e'' | f''1 | g''1 } \\new Staff { c'1 | d'1 e'1 | f'1 } \
         \\new Staff { c''1 | d''1 | e''1 } >>",
    ));
    let celesta = out.split("<part id=\"P1\"").nth(1).unwrap();
    let m3 = measures(celesta)[2];
    assert!(m3.contains("<forward>"), "{m3}");
    // The bar only the harp reaches stays empty in the other parts.
    let m4 = measures(celesta)[3];
    assert!(!m4.contains("<note") && !m4.contains("<forward>"), "{m4}");
}

#[test]
fn a_cross_staff_voice_sets_the_clef_of_the_staff_it_moved_to() {
    let out = xml("\\version \"2.24.0\"\n\\language \"english\"\n\
         voiceDown = { \\change Staff = \"lower\" \\voiceThree }\n\\score {\n\\new PianoStaff << \
         \\new Staff = \"upper\" << \\new Voice { c''1 | c''1 | c''1 } \
         \\new Voice { \\voiceTwo e'1 | e'4 \\voiceDown \\clef bass d c b, | s1 } >> \
         \\new Staff = \"lower\" \\new Voice { \\clef treble e'1 | s1 | c1 } >>\n\\layout {}\n}\n");
    let m2 = measures(&out)[1];
    assert_eq!(tags(m2, "clef"), ["<clef number=\"2\">"]);
}

#[test]
fn a_clef_that_restates_the_clef_in_force_is_not_printed() {
    let out = piano("c''1 | c''1", "e'4 d' \\clef treble c' b | c'1");
    assert_eq!(tags(&out, "clef").len(), 2);
    let out = piano("c''1 | c''1", "e'4 d' \\clef bass c b, | c1");
    assert_eq!(tags(&out, "clef").len(), 3);
}

#[test]
fn a_rhythmic_staff_prints_no_clef() {
    // A RhythmicStaff has no Clef_engraver: LilyPond prints neither its clef nor a change.
    let out = xml(&piece(
        "<< \\new Staff { c'1 | c'1 } \\new RhythmicStaff { c4 c c c | \\clef bass c1 } >>",
    ));
    let parts: Vec<&str> = out.split("<part id=").skip(1).collect();
    assert_eq!(tags(parts[0], "clef"), ["<clef>"]);
    assert_eq!(
        tags(parts[1], "clef"),
        ["<clef print-object=\"no\">", "<clef print-object=\"no\">"]
    );
}

#[test]
fn tuplet_brackets_print_where_lilypond_draws_them() {
    // LilyPond 2.26 draws no bracket line where one beam runs exactly from the tuplet's
    // first note to its last (beamed automatically or by hand, over a rest too) or where
    // the tuplet covers one note; a beam over two tuplets, a rest at either end or no beam
    // keeps the line. Checked against LilyPond's TupletBracket stencils.
    let out = staff(
        "\\time 2/4 \\tuplet 3/2 { c'8 d' e' } \\tuplet 3/2 { c'4 d'8 } | \
         \\time 4/4 \\tuplet 3/2 { c'8[ d' e' } \\tuplet 3/2 { f'8 g' a'] } \
         \\tuplet 3/2 { c'8 r d' } \\tuplet 3/2 { c'8[ r d'] } | \\time 2/4 \\tuplet 3/2 { f'4. s4. } | \
         \\tuplet 3/2 { c'8 d' r } c'4 | \\tuplet 3/2 { r8 d' e' } \\tuplet 3/2 { <c' e'>8 d' e' } | \
         \\time 4/4 \\tuplet 3/2 { c'16 d' e' } \\tuplet 3/2 { f' g' a' } \
         \\tuplet 3/2 { c'16 d' e' } \\tuplet 3/2 { f' g' a' } c'2 | \
         \\tuplet 6/4 { c'16 d' e' f' g' a' } c'4 c'2 | \\tuplet 3/2 { c'4 d' e' } c'2 | \
         \\tuplet 3/2 { c'8 d' e'~ } e'4 c'2",
    );
    let lines: Vec<&str> = tags(&out, "tuplet")
        .into_iter()
        .filter(|t| attr(t, "type") == Some("start"))
        .map(|t| attr(t, "bracket").unwrap_or("-"))
        .collect();
    assert_eq!(
        lines,
        [
            "no", "yes", "yes", "yes", "yes", "no", "no", "yes", "yes", "no", "yes", "yes", "yes",
            "yes", "no", "yes", "no"
        ]
    );
}

#[test]
fn a_bar_line_inside_a_cadenza_keeps_the_bar_number() {
    // Cadenza time does not count: the bar after `\cadenzaOff \bar "|"` is still bar 2
    // (LilyPond numbers its bar lines 2, (2), (2), 3).
    let out = staff(
        "\\time 4/4 c'1 | \\cadenzaOn c'8( d' e' f') \\bar \"\" g'( a' b' c'') \\cadenzaOff \
         \\bar \"|\" c'1( | d'1) |",
    );
    let numbers: Vec<_> = tags(&out, "measure")
        .iter()
        .map(|t| (attr(t, "number").unwrap(), attr(t, "implicit")))
        .collect();
    assert_eq!(
        numbers,
        [
            ("1", None),
            ("2", None),
            ("2", Some("yes")),
            ("2", Some("yes")),
            ("3", None)
        ]
    );
}

/// (type, number) of every `<dashes>` per part, each part separately.
fn dashes_by_part(xml: &str) -> Vec<Vec<(String, u32)>> {
    xml.split("<part id=")
        .skip(1)
        .map(|p| spans(p, "dashes"))
        .collect()
}

#[test]
fn dashes_of_voices_staves_and_spanners_take_numbers_in_document_order() {
    // LilyPond prints both text crescendos, each from bar 1 to bar 2.
    let out = piano(
        "c''2\\p\\cresc d''2 | e''1\\f |",
        "\\clef bass c2\\p\\cresc d2 | e1\\f |",
    );
    balanced(&out, "dashes", &["start"]);
    assert_eq!(
        dashes_by_part(&out)[0],
        [
            ("start".into(), 1),
            ("start".into(), 2),
            ("stop".into(), 1),
            ("stop".into(), 2)
        ]
    );
    let out = xml(&piece(
        "\\new Staff << { c''2\\cresc d''2 | e''1\\f } \\\\ { c'2\\cresc d'2 | e'1\\f } >>",
    ));
    balanced(&out, "dashes", &["start"]);
    // A text span and a text crescendo of one voice overlap: "rit." from C to A, "cresc."
    // from D to G.
    let out = staff(
        "\\override TextSpanner.bound-details.left.text = \"rit.\" c''4\\startTextSpan d''\\cresc \
         e'' f'' | g''2\\f a''2\\stopTextSpan | b''1 |",
    );
    balanced(&out, "dashes", &["start"]);
    let m2 = measures(&out)[1];
    let g = m2.find("<step>G</step>").unwrap();
    assert_eq!(spans(&m2[..g], "dashes"), [("stop".into(), 2)]);
    assert_eq!(spans(&m2[g..], "dashes"), [("stop".into(), 1)]);
}

#[test]
fn text_spans_are_engraved_as_lilypond_pairs_them() {
    // Unterminated: LilyPond prints nothing.
    let out = staff("c''1\\startTextSpan | d''1 | e''1");
    assert!(tags(&out, "dashes").is_empty(), "{out}");
    // A stop at the moment of its own start is ignored: the span runs to the next stop.
    let out = staff("c''2\\startTextSpan\\stopTextSpan d''2 | e''1\\stopTextSpan | f''1");
    assert_eq!(
        spans(&out, "dashes"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    assert!(measures(&out)[1].contains("<dashes type=\"stop\"/>"));
    // A second start while one is open is ignored; the first stop ends the span.
    let out =
        staff("c''2\\startTextSpan d''2\\startTextSpan | e''1\\stopTextSpan | f''1\\stopTextSpan");
    assert_eq!(
        spans(&out, "dashes"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    assert!(measures(&out)[1].contains("<dashes type=\"stop\"/>"));
}

/// The (type, number) of `tag` on the note with step `step` in `measure`.
fn on_note(measure: &str, step: &str, tag: &str) -> Vec<(String, u32)> {
    let at = measure.find(&format!("<step>{step}</step>")).unwrap();
    let start = measure[..at].rfind("<note").unwrap();
    let end = at + measure[at..].find("</note>").unwrap();
    spans(&measure[start..end], tag)
}

#[test]
fn a_chain_of_glissandi_joins_each_note_to_the_next() {
    // LilyPond prints three glissandi: C-D, D-E, E-F.
    let out = staff("c''4\\glissando d''4\\glissando e''4\\glissando f''4 | g''1");
    let m1 = measures(&out)[0];
    assert_eq!(on_note(m1, "C", "glissando"), [("start".into(), 1)]);
    for step in ["D", "E"] {
        assert_eq!(
            on_note(m1, step, "glissando"),
            [("stop".into(), 1), ("start".into(), 1)],
            "{step}"
        );
    }
    assert_eq!(on_note(m1, "F", "glissando"), [("stop".into(), 1)]);
}

#[test]
fn a_hairpin_ignores_a_terminator_at_its_own_start() {
    // LilyPond ignores `\!` where the hairpin starts: it runs to the `\f` in bar 3.
    let out = staff("c''2\\<\\! d''2 | e''2 f''2 | g''1\\f |");
    assert_eq!(tags(&out, "wedge").len(), 2);
    assert!(measures(&out)[0].contains("<wedge type=\"crescendo\"/>"));
    assert!(measures(&out)[2].contains("<wedge type=\"stop\"/>"));
    // With no later end it is unterminated, and LilyPond prints no hairpin.
    let out = staff("c''2\\<\\! d''2 | e''1 |");
    assert!(tags(&out, "wedge").is_empty(), "{out}");
    // A dynamic at its start moment is its left end, not its end.
    let out = staff("c''4\\<\\p d''4 e''4 f''4\\! | g''4\\>\\f a'' b'' c'''\\pp | d'''1 |");
    let m1 = measures(&out)[0];
    let f = m1.find("<step>F</step>").unwrap();
    assert!(m1[..f].contains("<wedge type=\"crescendo\"/>"), "{m1}");
    assert!(!m1[..m1.find("<step>D</step>").unwrap()].contains("<wedge type=\"stop\"/>"));
    let before_f = &m1[m1.find("<step>E</step>").unwrap()..f];
    assert!(before_f.contains("<wedge type=\"stop\"/>"), "{m1}");
    assert_eq!(tags(&out, "dynamics").len(), 3);
    // An unterminated hairpin takes the dynamics and hairpins joined to it on LilyPond's
    // dynamic line with it; a gap ends the line.
    let out = staff("c''4\\p\\< d''\\f\\> e'' f'' | g''1");
    assert!(
        tags(&out, "wedge").is_empty() && tags(&out, "dynamics").is_empty(),
        "{out}"
    );
    let out = staff("c''4\\p\\< d''\\f e''\\> f'' | g''1");
    assert_eq!(tags(&out, "wedge").len(), 2);
    assert_eq!(tags(&out, "dynamics").len(), 2);
}

#[test]
fn choir_staves_draw_bar_lines_per_staff() {
    // LilyPond's ChoirStaff has no span bars; a StaffGroup's bar lines run through.
    let out = xml(&piece(
        "<< \\new ChoirStaff << \\new Staff { c''1 } \\new Staff { c'1 } >> \
         \\new StaffGroup << \\new Staff { c''1 } \\new Staff { c'1 } >> >>",
    ));
    let bars: Vec<&str> = out
        .match_indices("<group-barline>")
        .map(|(i, _)| &out[i + 15..i + 15 + out[i + 15..].find('<').unwrap()])
        .collect();
    assert_eq!(bars, ["no", "yes"]);
}

#[test]
fn trill_lines_end_where_lilypond_ends_them() {
    // A stop on a spacer after a note ends the line on that note (the spacer is a <forward>).
    let out = xml(&piece(
        "\\new Staff << { c''1 | d''1 } \\\\ { c'2\\startTrillSpan s2\\stopTrillSpan | e'1 } >>",
    ));
    balanced(&out, "wavy-line", &["start"]);
    assert_eq!(
        spans(measures(&out)[0], "wavy-line"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    assert_eq!(tags(&out, "wavy-line").len(), 2);
    // A stop in a spacer line beside the note (one LilyPond Voice) ends the line there.
    let out = staff(
        "<< { c''1\\startTrillSpan } { s2. s4\\stopTrillSpan } >> | d''1 | e''1\\startTrillSpan | \
         f''1\\stopTrillSpan |",
    );
    balanced(&out, "wavy-line", &["start"]);
    assert_eq!(
        on_note(measures(&out)[0], "C", "wavy-line"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    // Left open, the line runs to the end of the music.
    let out = staff("c''2\\startTrillSpan d''2\\stopTrillSpan | e''1\\startTrillSpan |");
    balanced(&out, "wavy-line", &["start"]);
    assert_eq!(
        on_note(measures(&out)[1], "E", "wavy-line"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    // A stop at the moment of its own start is ignored: the line runs to E.
    let out = staff("c''2\\startTrillSpan\\stopTrillSpan d''2 | e''1\\stopTrillSpan | f''1");
    assert_eq!(
        on_note(measures(&out)[0], "C", "wavy-line"),
        [("start".into(), 1)]
    );
    assert_eq!(
        on_note(measures(&out)[1], "E", "wavy-line"),
        [("stop".into(), 1)]
    );
}

#[test]
fn a_pedal_released_while_up_prints_nothing() {
    // The second ending releases a pedal the first already released: LilyPond prints no "*".
    let out = staff(
        "\\clef bass \\repeat volta 2 { c4\\sustainOn d e f } \\alternative { { g1\\sustainOff } \
         { a1\\sustainOff } } | b,1 |",
    );
    balanced(&out, "pedal", &["start"]);
    assert_eq!(tags(&out, "pedal").len(), 2);
    // A release and a press with none down: the pedal goes down without "Ped.".
    let out = staff("\\clef bass c4\\sustainOff\\sustainOn d e f\\sustainOff | g1 |");
    assert_eq!(
        tags(&out, "pedal"),
        [
            "<pedal type=\"start\" sign=\"no\"/>",
            "<pedal type=\"stop\"/>"
        ]
    );
    let out = staff(
        "\\clef bass \\set Staff.pedalSustainStyle = #'bracket c4\\sustainOff\\sustainOn d e \
         f\\sustainOff | g1 |",
    );
    balanced(&out, "pedal", &["start"]);
    assert_eq!(tags(&out, "pedal").len(), 2);
    // `\sustainOn\sustainOff` on one note while down is a change: "*Ped." as written the
    // other way round.
    let out = staff(
        "\\clef bass c2\\sustainOn d2\\sustainOn\\sustainOff | e2\\sustainOff\\sustainOn \
         f2\\sustainOff | g1 |",
    );
    balanced(&out, "pedal", &["start"]);
    let types: Vec<_> = spans(&out, "pedal").into_iter().map(|(t, _)| t).collect();
    assert_eq!(types, ["start", "stop", "start", "stop", "start", "stop"]);
}

#[test]
fn slurs_with_spanner_ids_overlap() {
    // LilyPond prints four slurs in three bars; the ids are not durations.
    let out = staff(
        "c''4\\=1( d''\\=2( e''\\=2) f''\\=1) | g''4\\=1( a''\\=2( b''\\=1) c'''\\=2) | d'''1 |",
    );
    assert_eq!(measures(&out).len(), 3);
    balanced(&out, "slur", &["start"]);
    let m2 = measures(&out)[1];
    assert_eq!(on_note(m2, "G", "slur"), [("start".into(), 1)]);
    assert_eq!(on_note(m2, "A", "slur"), [("start".into(), 2)]);
    assert_eq!(on_note(m2, "B", "slur"), [("stop".into(), 1)]);
    assert_eq!(on_note(m2, "C", "slur"), [("stop".into(), 2)]);
    let out = staff("c''4\\=1\\( d''\\=2\\( e''\\=2\\) f''\\=1\\) | g''1 |");
    assert_eq!(measures(&out).len(), 2);
    assert_eq!(tags(&out, "slur").len(), 4);
}

#[test]
fn ottavas_are_engraved_per_staff_as_lilypond_draws_them() {
    // Straight from 8va to 15ma: the first bracket ends where the second starts.
    let out = staff(
        "c''4 \\ottava #1 c'''4 d''' e''' | \\ottava #2 c''''4 d'''' e'''' f'''' | \\ottava #0 c''1 |",
    );
    balanced(&out, "octave-shift", &["up", "down"]);
    assert_eq!(
        tags(measures(&out)[1], "octave-shift"),
        [
            "<octave-shift type=\"stop\" size=\"8\"/>",
            "<octave-shift type=\"down\" size=\"15\"/>"
        ]
    );
    // Left open, the bracket runs to the end.
    let out = staff("c''1 | \\ottava #1 c'''1 | d'''1 |");
    balanced(&out, "octave-shift", &["up", "down"]);
    assert!(measures(&out)[2].contains("<octave-shift type=\"stop\""));
    // The upper voice, written first, ends the shift the lower voice starts: the stop comes
    // first in the document (later in time) with the start's number.
    let out = xml(&piece(
        "\\new Staff << { c''2 \\ottava #0 d''2 | e''1 } \\\\ { \\ottava #1 a''2 b'' | c''1 } >>",
    ));
    assert_eq!(
        spans(&out, "octave-shift"),
        [("stop".into(), 1), ("down".into(), 1)]
    );
    // Two voices setting the same shift share one bracket.
    let out = xml(&piece(
        "\\new Staff << { \\ottava #1 c'''4 d''' e''' f''' | \\ottava #0 c''1 } \\\\ \
         { \\ottava #1 a''2 b'' | \\ottava #0 c'1 } >>",
    ));
    assert_eq!(tags(&out, "octave-shift").len(), 2);
}

#[test]
fn a_slur_does_not_reach_into_a_voice_branch() {
    // `\\` engraves the first branch in a Voice of its own: "cannot end slur", "unterminated
    // slur", nothing printed.
    let out = staff("c''2( << { d''4) e'' } \\\\ { b'2 } >> | f''1 |");
    assert!(tags(&out, "slur").is_empty(), "{out}");
    // A slur of the outer voice goes on over the branch; one inside the branch is its own.
    let out = staff("c''2( << { d''4( e'') } \\\\ { b'2 } >> | f''1) |");
    balanced(&out, "slur", &["start"]);
    assert_eq!(tags(&out, "slur").len(), 4);
    assert_eq!(on_note(measures(&out)[1], "F", "slur").len(), 1);
    // A branch starting where the previous one ended goes on in its Voice; after the branch
    // the outer voice cannot end the branch's slur.
    let out = staff("<< { c''2( d'' } \\\\ { a'1 } >> << { e''2) f'' } \\\\ { g'1 } >> | g''1 |");
    assert_eq!(tags(&out, "slur").len(), 2);
    let out = staff("<< { c''2( d'' } \\\\ { a'1 } >> e''2) f'' | g''1 |");
    assert!(tags(&out, "slur").is_empty(), "{out}");
}

#[test]
fn a_hairpin_in_a_spacer_line_ends_where_the_notes_line_ends_it() {
    // One LilyPond Voice: the spacer line's hairpin ends at the `\f` of the notes, though the
    // notes are walked first. LilyPond: p, a hairpin from m1+0 to m2+0, f.
    let out = staff("<< { c''1\\p d''1\\f } { s2\\< s2 s1 } >>");
    assert_eq!(
        tags(&out, "wedge"),
        ["<wedge type=\"crescendo\"/>", "<wedge type=\"stop\"/>"]
    );
    let m2 = measures(&out)[1];
    let stop = m2.find("<wedge type=\"stop\"/>").unwrap();
    assert!(stop < m2.find("<f/>").unwrap(), "{m2}");
    // Started halfway through the bar, and as a text crescendo up to the f.
    let out = staff("<< { c''1 d''1\\f } { s2 s2\\< s1 } >>");
    assert_eq!(tags(&out, "wedge").len(), 2);
    assert!(measures(&out)[1].contains("<wedge type=\"stop\"/>"));
    let out = staff("<< { c''1 d''1\\f } { s2 s2\\cresc s1 } >>");
    assert_eq!(
        spans(&out, "dashes"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    assert!(measures(&out)[0].contains(">cresc.</words>"));
    // A spacer hairpin that a later one of the notes ends: one line, unterminated, none
    // printed but the notes' first hairpin.
    for music in [
        "<< { c''4\\< d''4\\! e''4 f''4 | g''1\\> } { s2 s2\\< | s1 } >>",
        "<< { c''4\\< d''4\\! e''4 f''4 | g''1\\!\\> } { s2 s2\\< | s1 } >>",
    ] {
        let out = staff(music);
        assert_eq!(
            tags(&out, "wedge"),
            ["<wedge type=\"crescendo\"/>", "<wedge type=\"stop\"/>"],
            "{music}"
        );
        assert!(!measures(&out)[1].contains("<wedge"), "{music}");
    }
}

#[test]
fn a_text_span_joins_the_notes_and_the_spacer_line_beside_them() {
    // LilyPond: m1+0 to m2+1/2, and m1+1/2 to m2+0.
    for music in [
        "<< { c''1\\startTextSpan d''1 } { s1 s2 s2\\stopTextSpan } >> e''1",
        "<< { c''1 d''1\\stopTextSpan } { s2 s2\\startTextSpan s1 } >> e''1",
    ] {
        let out = staff(music);
        assert_eq!(
            spans(&out, "dashes"),
            [("start".into(), 1), ("stop".into(), 1)],
            "{music}"
        );
        assert!(
            measures(&out)[1].contains("<dashes type=\"stop\"/>"),
            "{music}"
        );
    }
}

#[test]
fn a_hairpin_line_ends_before_a_dynamic_with_a_side_of_its_own() {
    // `^\f` starts a new DynamicLineSpanner: the unterminated `\>` takes only that one with it.
    let out = staff("c''4\\< d''^\\f\\> e'' f'' | g''1");
    assert_eq!(
        tags(&out, "wedge"),
        ["<wedge type=\"crescendo\"/>", "<wedge type=\"stop\"/>"]
    );
    assert!(tags(&out, "dynamics").is_empty(), "{out}");
    // The same side as the line's (below) joins it, and all goes.
    let out = staff("c''4\\< d''_\\f\\> e'' f'' | g''1");
    assert!(tags(&out, "wedge").is_empty(), "{out}");
    // `\dynamicUp` puts the line above: `_\f` starts a new one.
    let out = staff("\\dynamicUp c''4\\< d''_\\f\\> e'' f'' | g''1");
    assert_eq!(tags(&out, "wedge").len(), 2);
    // A dynamic with its own side at a hairpin's start leaves the hairpin on a line of its own.
    let out = staff("c''4^\\p\\< d''\\f\\> e'' f'' | g''1");
    assert_eq!(tags(&out, "wedge").len(), 2);
    assert!(tags(&out, "dynamics").is_empty(), "{out}");
}

#[test]
fn a_timed_hairpin_takes_only_its_own_line_with_it() {
    // LilyPond drops the `\after` crescendo and the unterminated `\>`; p and the C to D
    // crescendo print.
    let out = staff("c''4\\p\\< d''\\! \\after 4 \\< e''2 | f''2\\!\\> g''2");
    assert_eq!(
        tags(&out, "wedge"),
        ["<wedge type=\"crescendo\"/>", "<wedge type=\"stop\"/>"]
    );
    assert_eq!(tags(&out, "dynamics").len(), 1);
    assert!(!measures(&out)[1].contains("<wedge"), "{out}");
}

#[test]
fn a_hairpin_does_not_cross_a_voice_branch() {
    // `\\` engraves the first branch in Voice "1": "unterminated crescendo" both ways.
    for music in [
        "<< { c''2\\< d''2 } \\\\ { e'1 } >> e''1\\!",
        "c''1\\< << { d''2 e''2\\! } \\\\ { e'1 } >> f''1",
    ] {
        let out = staff(music);
        assert!(tags(&out, "wedge").is_empty(), "{music}: {out}");
    }
    // A hairpin of the outer voice runs on over the branch.
    let out = staff("c''1\\< << { d''2 e''2 } \\\\ { e'1 } >> f''1\\!");
    assert_eq!(tags(&out, "wedge").len(), 2);
}

#[test]
fn a_note_that_ends_a_slur_starts_the_next_whatever_the_order() {
    // LilyPond ends slurs before it starts them at a moment: C to E and E to F both ways.
    for music in ["c'4( d' e'() f') | g'1", "c'4( d' e')( f') | g'1"] {
        let out = staff(music);
        balanced(&out, "slur", &["start"]);
        let m1 = measures(&out)[0];
        assert_eq!(
            on_note(m1, "E", "slur"),
            [("stop".into(), 1), ("start".into(), 1)],
            "{music}"
        );
        assert_eq!(on_note(m1, "F", "slur"), [("stop".into(), 1)], "{music}");
    }
}

#[test]
fn slurs_with_symbol_ids_overlap() {
    // `"a"` and `#'a` name one id.
    for music in [
        "c'4\\=\"a\"( d'\\=\"b\"( e'\\=\"a\") f'\\=\"b\") | g'1",
        "c'4\\=#'a( d'\\=#'b( e'\\=\"a\") f'\\=#'b) | g'1",
    ] {
        let out = staff(music);
        balanced(&out, "slur", &["start"]);
        let m1 = measures(&out)[0];
        assert_eq!(on_note(m1, "C", "slur"), [("start".into(), 1)], "{music}");
        assert_eq!(on_note(m1, "D", "slur"), [("start".into(), 2)], "{music}");
        assert_eq!(on_note(m1, "E", "slur"), [("stop".into(), 1)], "{music}");
        assert_eq!(on_note(m1, "F", "slur"), [("stop".into(), 2)], "{music}");
    }
    // A second open of one id is ignored; an integer id is another id.
    let out = staff("c'4\\=\"a\"( d'\\=#'a( e'\\=\"a\") f'\\=1) | g'1");
    assert_eq!(
        spans(&out, "slur"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
}

#[test]
fn a_slur_with_an_id_keeps_its_number_while_a_branch_slurs() {
    // LilyPond: one slur, C to F; the branch's slur is unterminated and its close cannot end
    // one.
    let out = staff(
        "\\time 4/4 c''4\\=1( << { d''4( e''4 } \\\\ { f'4 g'4 } >> f''4\\=1) | << { g''4) a''4 } \
         \\\\ { b'4 c''4 } >> b''2 |",
    );
    assert_eq!(
        spans(&out, "slur"),
        [("start".into(), 1), ("stop".into(), 1)]
    );
    assert_eq!(
        on_note(measures(&out)[0], "C", "slur"),
        [("start".into(), 1)]
    );
}

#[test]
fn a_restated_ottava_starts_a_new_bracket() {
    // LilyPond ends the bracket at every `\ottava` and starts a new one with its own label.
    let out = staff("\\ottava #1 c'''4 d''' \\ottava #1 e''' f''' | \\ottava #0 g''1");
    balanced(&out, "octave-shift", &["up", "down"]);
    assert_eq!(
        spans(&out, "octave-shift"),
        [
            ("down".into(), 1),
            ("stop".into(), 1),
            ("down".into(), 1),
            ("stop".into(), 1)
        ]
    );
    let m1 = measures(&out)[0];
    let e = m1.find("<step>E</step>").unwrap();
    assert_eq!(spans(&m1[..e], "octave-shift").len(), 3);
}

#[test]
fn the_last_ottava_written_at_a_beat_sets_its_bracket() {
    let out = staff(
        r"\ottava #1 c'''4 d''' \ottava #0 \ottava #2 e''''4 \ottava #-1 \ottava #0 f'4",
    );
    let marks: Vec<_> = tags(&out, "octave-shift")
        .into_iter()
        .map(|tag| (attr(tag, "type").unwrap(), attr(tag, "size").unwrap()))
        .collect();
    assert_eq!(marks, [("down", "8"), ("stop", "8"), ("down", "15"), ("stop", "15")]);
    let before_e = out.split("<step>E</step>").next().unwrap();
    assert_eq!(tags(before_e, "octave-shift").len(), 3);
    let before_f = out.split("<step>F</step>").next().unwrap();
    assert_eq!(tags(before_f, "octave-shift").len(), 4);
}

#[test]
fn octave_changes_in_two_voices_use_the_duration_before_the_principal() {
    let source = r"\new Staff << \new Voice { c''4 \ottava #1 \grace { d''8 } e''2. }
        \new Voice { f'4 \ottava #-2 \grace { g'16 } a'2. \ottava #0 } >>";
    let out = xml(&piece(source));
    let shifts = |xml: &str| {
        tags(xml, "octave-shift")
            .into_iter()
            .map(|tag| {
                (
                    attr(tag, "type").unwrap().to_owned(),
                    attr(tag, "size").unwrap().to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    let expected = [("down", "8"), ("stop", "8"), ("up", "15"), ("stop", "15")];
    assert_eq!(
        shifts(&out),
        expected.map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    assert_eq!(shifts(out.split("<step>D</step>").next().unwrap()).len(), 1);
    assert_eq!(shifts(out.split("<step>G</step>").next().unwrap()).len(), 3);

    // Two sixteenths cover the same interval as an eighth and share one bracket.
    let same = xml(&piece(&source.replace(
        r"\ottava #-2 \grace { g'16 }",
        r"\ottava #1 \grace { g'16 b'16 }",
    )));
    assert_eq!(tags(&same, "octave-shift").len(), 2);
}

#[test]
fn clefs_in_different_grace_voices_follow_time_even_if_the_later_one_is_written_first() {
    let score = r"\new Staff << \new Voice { c'1 | \clef bass e'1 }
        \new Voice { d'1 | \clef alto \grace { f'16 } a'1 } >>";
    let out = xml(&piece(score));
    let m = measures(&out)[1];
    let c = m.find("<sign>C</sign>").unwrap();
    let f = m.find("<sign>F</sign>").unwrap();
    assert!(c < f && f < m.find("<step>E</step>").unwrap(), "{m}");
}

#[test]
fn a_trill_line_of_a_spacer_line_goes_to_the_notes_beside_it() {
    // LilyPond: a trill line from m1+0 to m2+0, both ends on the spacer line.
    let out = staff("<< { c''1 d''1 } { s2\\startTrillSpan s2 s2\\stopTrillSpan s2 } >> e''1");
    balanced(&out, "wavy-line", &["start"]);
    assert_eq!(
        on_note(measures(&out)[0], "C", "wavy-line"),
        [("start".into(), 1)]
    );
    assert_eq!(
        on_note(measures(&out)[1], "D", "wavy-line"),
        [("stop".into(), 1)]
    );
}

#[test]
fn a_press_after_an_ignored_release_prints_its_sign() {
    // LilyPond ignores the releases with the pedal up ("cannot find start of piano pedal") and
    // prints "Ped." at D and "*" at E.
    let out = staff("c'4\\sustainOff d'\\sustainOn e'\\sustainOff f'\\sustainOff | g'1");
    assert_eq!(
        tags(&out, "pedal"),
        ["<pedal type=\"start\"/>", "<pedal type=\"stop\"/>"]
    );
    let out = staff(
        "\\set Staff.pedalSustainStyle = #'mixed c'4\\sustainOff d'\\sustainOn e'\\sustainOff \
         f'\\sustainOff | g'1",
    );
    assert_eq!(
        tags(&out, "pedal"),
        [
            "<pedal type=\"start\" line=\"yes\" sign=\"yes\"/>",
            "<pedal type=\"stop\" line=\"yes\"/>"
        ]
    );
}

#[test]
fn a_press_while_down_drops_the_open_bracket() {
    // Bracket style: LilyPond prints one bracket, D to E; the press at C draws nothing.
    let out = staff(
        "\\set Staff.pedalSustainStyle = #'bracket c'4\\sustainOn d'\\sustainOn e'\\sustainOff f' \
         | g'1",
    );
    balanced(&out, "pedal", &["start"]);
    assert_eq!(
        tags(&out, "pedal"),
        [
            "<pedal type=\"start\" line=\"no\" sign=\"no\"/>",
            "<pedal type=\"stop\" line=\"no\" sign=\"no\"/>",
            "<pedal type=\"start\" line=\"yes\" sign=\"no\"/>",
            "<pedal type=\"stop\" line=\"yes\" sign=\"no\"/>"
        ]
    );
    // Mixed: "Ped." at C and at D, the bracket from D to E.
    let out = staff(
        "\\set Staff.pedalSustainStyle = #'mixed c'4\\sustainOn d'\\sustainOn e'\\sustainOff f' \
         | g'1",
    );
    assert_eq!(
        tags(&out, "pedal"),
        [
            "<pedal type=\"start\" line=\"no\" sign=\"yes\"/>",
            "<pedal type=\"stop\" line=\"no\" sign=\"no\"/>",
            "<pedal type=\"start\" line=\"yes\" sign=\"yes\"/>",
            "<pedal type=\"stop\" line=\"yes\"/>"
        ]
    );
}

#[test]
fn pedals_of_the_voices_of_a_staff_go_in_time_order() {
    // The release is in the voice written first, the press in the second: LilyPond prints
    // "Ped." at m1+0 and "*" at m1+1/2.
    let out = staff("\\clef bass << { c'2 e'2\\sustainOff } \\\\ { c2\\sustainOn g,2 } >> | c1 |");
    assert_eq!(
        tags(&out, "pedal"),
        ["<pedal type=\"stop\"/>", "<pedal type=\"start\"/>"]
    );
}

#[test]
fn pedal_marks_pair_only_with_the_marks_written() {
    // The lower voice only skips through bar 2, so it is not written there with its release;
    // the press in bar 3 still pairs (the open pedal ends without a sign).
    let out = staff(
        "<< { c''1\\sustainOn | d''1 | e''1\\sustainOn | f''1\\sustainOff } \\\\ \
         { a'1 | s2 s2\\sustainOff | a'1 | a'1 } >>",
    );
    balanced(&out, "pedal", &["start"]);
    // Two staves of a piano press at one moment: one pedal in the part's MusicXML.
    let out = piano(
        "c''1\\sustainOn | d''1\\sustainOff",
        "\\clef bass c1\\sustainOn | d1\\sustainOff",
    );
    balanced(&out, "pedal", &["start"]);
}
