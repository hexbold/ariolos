//! Chord symbols (ChordNames, `\chords`) and figured bass (FiguredBass, `\figures`) as
//! MusicXML `<harmony>` and `<figured-bass>`, from the source path and from the editor's
//! model (which keeps chord and figure mode music as text).

use ariolos_musicxml::{export_request, export_source, interpret_source};

fn xml(source: &str) -> String {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

/// The editor's model path: `ariolos_score::parse_detailed` and its positions.
fn xml_from_model(source: &str) -> String {
    let parsed = ariolos_score::parse_detailed(source).unwrap();
    let request = serde_json::json!({
        "model": serde_json::to_value(&parsed.score).unwrap(),
        "source": source,
        "positions": parsed.positions,
    });
    let out = export_request(request.to_string().as_bytes()).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

fn piece(defs: &str, score: &str) -> String {
    format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n{defs}\n\\score {{\n  <<\n{score}\n  >>\n  \\layout {{}}\n}}\n"
    )
}

/// Every `<tag>` element as one line of its text content, in document order.
fn elements(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        if !after.starts_with([' ', '>', '/']) {
            rest = after;
            continue;
        }
        let end = after.find(&close).map_or(after.len(), |e| e + close.len());
        let body = &after[..end];
        // Attributes keep their leading space: `harmony print-object="no">..`.
        let line: Vec<&str> = body
            .split('\n')
            .enumerate()
            .map(|(k, l)| if k == 0 { l.trim_end() } else { l.trim() })
            .filter(|l| !l.is_empty())
            .collect();
        out.push(format!("{tag}{}", line.join("")));
        rest = &after[end..];
    }
    out
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

const MELODY: &str = "mel = { c'4 d' e' f' | g'2 a'2 | b'1 | c''1 }";

#[test]
fn chord_names_become_harmony_in_the_staff_below() {
    let src = piece(
        &format!("{MELODY}\nch = \\chordmode {{ c4:m7 f4:7.9- s2 | g1/b | r1 | bf1:maj9/+d }}"),
        "    \\new ChordNames \\ch\n    \\new Staff \\mel",
    );
    let out = xml(&src);
    let h = elements(&out, "harmony");
    assert_eq!(h.len(), 5, "{h:#?}");
    assert!(h[0].contains("<root-step>C</root-step>"));
    assert!(h[0].contains("<kind text=\"m7\">minor-seventh</kind>"));
    assert!(h[1].contains("<kind text=\"7\">dominant</kind>"));
    assert!(h[1].contains(
        "<degree><degree-value>9</degree-value><degree-alter>-1</degree-alter><degree-type>add</degree-type></degree>"
    ));
    assert!(h[2].contains("<bass><bass-step>B</bass-step></bass>"));
    // A rest is no chord: kind none and an unprinted root.
    assert!(h[3].contains("<root-step text=\"\">C</root-step>"));
    assert!(h[3].contains("<kind text=\"N.C.\">none</kind>"));
    assert!(h[4].contains("<root-alter>-1</root-alter>"));
    assert!(h[4].contains("major-ninth"));
    assert!(h[4].contains("<bass-step>D</bass-step>"));
    // One part only, and the chord names do not sound or add notes.
    assert_eq!(count(&out, "<score-part "), 1);
    assert_eq!(count(&out, "<note"), 8);
    // The model path (chord mode kept as text) writes the same document.
    assert_eq!(xml_from_model(&src), out);
}

#[test]
fn a_change_inside_a_held_note_is_offset_and_repeats_are_hidden_with_chord_changes() {
    let src = piece(
        "mel = { c'1 | c'1 | c'1 }\nch = \\chordmode { c2 g2 | g1 | c1 }",
        "    \\new ChordNames \\with { chordChanges = ##t } \\ch\n    \\new Staff \\mel",
    );
    let out = xml(&src);
    let h = elements(&out, "harmony");
    assert_eq!(h.len(), 4);
    // G on beat 3 of a whole note: before that note, offset by two quarters.
    assert!(h[1].contains("<offset>2</offset>"), "{h:#?}");
    assert!(h[2].starts_with("harmony print-object=\"no\""));
    assert!(!h[3].contains("print-object"));
    let src = piece(
        "mel = { c'1 | c'1 | c'1 }\nch = \\chordmode { c2 g2 | g1 | c1 }",
        "    \\new ChordNames { \\set chordChanges = ##t \\ch }\n    \\new Staff \\mel",
    );
    assert_eq!(xml(&src), out);
}

#[test]
fn chord_changes_reprint_a_repeated_chord_after_an_explicit_break() {
    let src = piece(
        "mel = { c'1 | c'1 \\break | c'1 | c'1 }\nch = \\chordmode { c1 | c1 | c1 | c2 c2 }",
        "    \\new ChordNames \\with { chordChanges = ##t } \\ch\n    \\new Staff \\mel",
    );
    for out in [xml(&src), xml_from_model(&src)] {
        let h = elements(&out, "harmony");
        assert_eq!(h.len(), 5, "{h:#?}");
        let hidden: Vec<bool> = h.iter().map(|x| x.contains("print-object")).collect();
        // Bar 3 starts the second line; the mid-bar repeat in bar 4 stays hidden.
        assert_eq!(hidden, [false, true, false, true, true], "{h:#?}");
    }
}

/// LilyPond 2.26 prints "N.C." for a multi-measure rest too (once per `R`), and
/// `chordChanges` hides a repeated "N.C." as it hides a repeated chord.
#[test]
fn multi_measure_rests_are_no_chord_and_chord_changes_hide_repeats() {
    let mel = "mel = { c'1 | c'1 | c'1 | c'1 | c'1 | c'1 }";
    let src = piece(
        &format!("{mel}\nch = \\chordmode {{ c1 | R1*2 | R1 | r2 r2 | d1 }}"),
        "    \\new ChordNames \\ch\n    \\new Staff \\mel",
    );
    for out in [xml(&src), xml_from_model(&src)] {
        let h = elements(&out, "harmony");
        let nc: Vec<bool> = h.iter().map(|x| x.contains("N.C.")).collect();
        assert_eq!(nc, [false, true, true, true, true, false], "{h:#?}");
        // No chord symbol is hidden (the starting tempo's metronome mark does not print).
        assert!(h.iter().all(|x| !x.contains("print-object")), "{h:#?}");
        assert_eq!(count(&out, "<note"), 6);
    }
    let src = piece(
        &format!("{mel}\nch = \\chordmode {{ c1 | r1 | R1 | s1 | r2 c2 | r1 }}"),
        "    \\new ChordNames \\with { chordChanges = ##t } \\ch\n    \\new Staff \\mel",
    );
    for out in [xml(&src), xml_from_model(&src)] {
        let h = elements(&out, "harmony");
        let shown: Vec<bool> = h.iter().map(|x| !x.contains("print-object")).collect();
        // c, N.C., (N.C.), (N.C.), C, N.C.: the skip keeps the last symbol.
        assert_eq!(h.len(), 6, "{h:#?}");
        assert_eq!(shown, [true, true, false, false, true, true], "{h:#?}");
    }
}

#[test]
fn chords_keyword_transpose_and_transposing_parts() {
    // `\chords` is its own ChordNames context; `\transpose` moves the symbols.
    let src = piece(MELODY, "    \\chords { c1 c c c }\n    \\new Staff \\mel");
    let h = elements(&xml(&src), "harmony");
    assert_eq!(h.len(), 4);
    let src = piece(
        &format!("{MELODY}\nch = \\chordmode {{ c1 c c c/g }}"),
        "    \\new ChordNames { \\transpose c d \\ch }\n    \\new Staff \\mel",
    );
    let h = elements(&xml(&src), "harmony");
    assert_eq!(h.len(), 4);
    assert!(h.iter().all(|x| x.contains("<root-step>D</root-step>")));
    assert!(h[3].contains("<bass-step>A</bass-step>"));
    // A tenor saxophone (a major ninth down) shows written pitch, like its notes.
    let src = piece(
        "sax = { \\transposition bf, g'1 }\nch = \\chordmode { f1:7 }",
        "    \\new ChordNames \\ch\n    \\new Staff \\sax",
    );
    let h = elements(&xml(&src), "harmony");
    assert!(h[0].contains("<root-step>G</root-step>"), "{h:#?}");
    assert!(!h[0].contains("root-alter"));
}

#[test]
fn chord_names_from_notes_name_the_lowest_note_as_root() {
    let src = piece(
        "rh = { <a c' e'>1 | <g b d' f'>1 }",
        "    \\new ChordNames \\rh\n    \\new PianoStaff <<\n      \\new Staff \\rh\n      \\new Staff { \\clef bass c1 | c1 }\n    >>",
    );
    let h = elements(&xml(&src), "harmony");
    assert_eq!(h.len(), 2);
    assert!(h[0].contains("<root-step>A</root-step>") && h[0].contains(">minor</kind>"));
    assert!(h[1].contains(">dominant</kind>") && h[1].contains("<staff>1</staff>"));
}

#[test]
fn figured_bass_goes_to_the_staff_above_with_durations_and_extenders() {
    let src = piece(
        "bass = { \\clef bass c2 g,2 | a,1 }\nfig = \\figuremode { <6>4 <6 5> <_+>2 | s2 \\bassFigureExtendersOn <6 4>4 <6 3> }",
        "    \\new Staff \\bass\n    \\new FiguredBass \\fig",
    );
    let out = xml(&src);
    let f = elements(&out, "figured-bass");
    assert_eq!(f.len(), 6, "{f:#?}");
    // Two groups under the held C, a quarter each.
    assert!(f[0].contains("<figure-number>6</figure-number></figure><duration>1</duration>"));
    assert!(f[1].contains("<figure-number>5</figure-number>"));
    assert!(f[2].contains("<prefix>sharp</prefix>"));
    // A group starting on beat 3 of a held whole note: an unprinted placeholder first.
    assert!(
        f[3].starts_with("figured-bass print-object=\"no\"")
            && f[3].contains("<duration>2</duration>")
    );
    assert!(f[4].contains("<figure-number>6</figure-number><extend type=\"start\"/>"));
    assert!(f[5].contains("<figure><extend type=\"stop\"/></figure>"));
    assert!(f[5].contains("<figure-number>3</figure-number>"));
    assert_eq!(count(&out, "<score-part "), 1);
    assert_eq!(xml_from_model(&src), out);
    // `\figures` makes its own FiguredBass context.
    let src2 = piece(
        "bass = { \\clef bass c2 g,2 | a,1 }",
        "    \\new Staff \\bass\n    \\figures { <6>2 <7>2 | <5>1 }",
    );
    assert_eq!(count(&xml(&src2), "<figured-bass>"), 3);
}

#[test]
fn chord_mode_on_a_staff_is_notes_and_chord_names_add_none() {
    let src = piece(
        &format!("{MELODY}\nch = \\chordmode {{ c1:m7 f,1:7 g1 c1 }}"),
        "    \\new ChordNames \\ch\n    \\new Staff \\mel\n    \\new Staff \\ch",
    );
    let out = xml(&src);
    assert_eq!(count(&out, "<harmony"), 4);
    assert_eq!(count(&out, "<chord/>"), 3 + 3 + 2 + 2);
    // The model path reads the chord-mode staff from its text: the same notes.
    assert_eq!(xml_from_model(&src), out);
    // The playback timeline has the chord-mode staff's notes, but no chord names.
    let tl = interpret_source(&src).unwrap().timeline;
    let notes: usize = tl
        .voices
        .iter()
        .flat_map(|v| v.events.iter())
        .map(|e| match &e.kind {
            ariolos_musicxml::timeline::EvKind::Note(h) => h.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(notes, 8 + 4 + 4 + 3 + 3);
}

#[test]
fn figures_written_inside_a_staff_belong_to_it() {
    let src = piece(
        "bass = { \\clef bass c2 g,2 }\nfig = \\figuremode { <6>2 <7>2 }",
        "    \\new Staff { \\clef treble c''1 }\n    \\new Staff << \\bass \\fig >>",
    );
    let out = xml(&src);
    let p2 = &out[out.find("<part id=\"P2\"").unwrap()..];
    assert_eq!(count(&out, "<figured-bass>"), 2);
    assert_eq!(count(p2, "<figured-bass>"), 2);
    assert_eq!(count(&out, "<score-part "), 2);
    assert_eq!(count(p2, "<note"), 2);
}

#[test]
fn chord_and_figure_lines_without_a_duration_take_the_one_written_before_them() {
    // LilyPond carries the last note's duration into the next expression; `\skip`,
    // `\partial` and `\tempo` durations do not count.
    let src = piece(
        "bass = { \\clef bass \\tempo 8 = 60 c2 d2 | e2 f2 \\skip 1 }\nch = \\chordmode { c f:7 g c }\nfig = \\figuremode { <6> <6 4> <5> <7> }",
        "    \\new ChordNames \\ch\n    \\new Staff \\bass\n    \\new FiguredBass \\fig",
    );
    let out = xml(&src);
    let h = elements(&out, "harmony");
    assert_eq!(h.len(), 4);
    assert!(h.iter().all(|x| !x.contains("<offset>")), "{h:#?}");
    let f = elements(&out, "figured-bass");
    assert_eq!(f.len(), 4, "{f:#?}");
    assert!(f.iter().all(|x| x.contains("<duration>2</duration>")));
    assert_eq!(xml_from_model(&src), out);
}

#[test]
fn figure_accidentals_and_plus_set_to_the_right_become_suffixes() {
    let src = piece(
        "bass = { \\clef bass c2 g,2 | a,1 }\nfig = \\figuremode { <6->2 \\set figuredBassAlterationDirection = #RIGHT <6->2 | \\set figuredBassPlusDirection = #RIGHT <4\\+>2 \\unset figuredBassAlterationDirection <3+>2 }",
        "    \\new Staff \\bass\n    \\new FiguredBass \\with { figuredBassPlusDirection = #LEFT } \\fig",
    );
    for out in [xml(&src), xml_from_model(&src)] {
        let f = elements(&out, "figured-bass");
        assert_eq!(f.len(), 4, "{f:#?}");
        assert!(f[0].contains("<prefix>flat</prefix><figure-number>6</figure-number></figure>"));
        assert!(f[1].contains("<figure-number>6</figure-number><suffix>flat</suffix>"));
        assert!(f[2].contains("<figure-number>4</figure-number><suffix>plus</suffix>"));
        assert!(f[3].contains("<prefix>sharp</prefix><figure-number>3</figure-number></figure>"));
    }
}
