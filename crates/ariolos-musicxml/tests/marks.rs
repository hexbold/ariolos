//! Notation marks and techniques: fermata shapes, caesura, circled hairpin tips and hairpins
//! over held notes, dynamics in markups, compound ornaments, arpeggio styles, pedals, note
//! heads, text spanners and text crescendos, metric relations, pitched and chained trills,
//! let-ring ties and soft accents.

use ariolos_musicxml::export_source;

fn xml(source: &str) -> String {
    let out = export_source(source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

fn staff(music: &str) -> String {
    xml(&format!(
        "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n\\new Staff {{ {music} }}\n  \\layout {{}}\n}}\n"
    ))
}

/// The start tags `<tag ...>` / `<tag .../>` of every `tag` element, in document order.
fn tags(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    xml.match_indices(&open)
        .filter(|(i, _)| xml[i + open.len()..].starts_with([' ', '>', '/']))
        .map(|(i, _)| {
            let end = xml[i..].find('>').unwrap();
            xml[i..=i + end].to_string()
        })
        .collect()
}

/// The text of every `<tag>` element, in document order.
fn texts(xml: &str, tag: &str) -> Vec<String> {
    let close = format!("</{tag}>");
    tags(xml, tag)
        .iter()
        .zip(
            xml.match_indices(&format!("<{tag}"))
                .filter(|(i, _)| xml[i + tag.len() + 1..].starts_with([' ', '>', '/'])),
        )
        .filter(|(t, _)| !t.ends_with("/>"))
        .map(|(t, (i, _))| {
            let body = &xml[i + t.len()..];
            body[..body.find(&close).unwrap()].to_string()
        })
        .collect()
}

#[test]
fn fermata_shapes_and_caesura() {
    let out = staff("c'4\\fermata d'4\\shortfermata e'4\\longfermata f'4\\verylongfermata \\caesura | g'1\\breathe");
    assert_eq!(texts(&out, "fermata"), vec!["angled", "square"]);
    assert_eq!(tags(&out, "fermata").len(), 4);
    assert_eq!(out.matches("<caesura/>").count(), 1);
    assert_eq!(out.matches("<breath-mark/>").count(), 1);
}

#[test]
fn fermatas_follow_the_voice_side() {
    // \voiceTwo puts scripts below (an explicit ^ still goes above), as does the lower voice
    // of << .. \\ .. >>.
    let out = staff("<< { \\voiceOne c''2\\fermata d''2 } \\new Voice { \\voiceTwo e'2\\fermata f'2^\\fermata } >> | << { g'2\\fermata a'2 } \\\\ { b2\\fermata c'2 } >>");
    let sides: Vec<String> = tags(&out, "fermata")
        .iter()
        .map(|t| t.split('"').nth(1).unwrap().to_string())
        .collect();
    assert_eq!(sides.len(), 5, "{sides:?}");
    assert_eq!(
        sides.iter().filter(|s| *s == "inverted").count(),
        2,
        "{sides:?}"
    );
}

#[test]
fn circled_tips_mark_the_narrow_end() {
    let out = staff("\\override Hairpin.circled-tip = ##t c'1\\< | d'1\\p\\> | e'1\\! |");
    assert_eq!(
        tags(&out, "wedge"),
        vec![
            "<wedge type=\"crescendo\" niente=\"yes\"/>",
            "<wedge type=\"stop\"/>",
            "<wedge type=\"diminuendo\"/>",
            "<wedge type=\"stop\" niente=\"yes\"/>",
        ]
    );
    // `\once` reaches only the hairpin that starts at the next moment.
    let out = staff("\\once \\override Hairpin.circled-tip = ##t c'2\\> r2\\! | d'2\\> r2\\! |");
    assert_eq!(out.matches("niente=\"yes\"").count(), 1);
}

#[test]
fn hairpins_on_a_held_note_end_where_the_next_starts() {
    // A spacer line shares the note's voice; `\after` takes effect after the note's own marks.
    let out =
        staff("<< c''1\\p { s2\\< s2\\> } >> | b'1\\pp | \\after 2 \\> e''1\\p\\< | c''1\\pp |");
    let wedges: Vec<String> = tags(&out, "wedge");
    assert_eq!(
        wedges,
        vec![
            "<wedge type=\"crescendo\"/>",
            "<wedge type=\"stop\"/>",
            "<wedge type=\"diminuendo\"/>",
            "<wedge type=\"stop\"/>",
            "<wedge type=\"crescendo\"/>",
            "<wedge type=\"stop\"/>",
            "<wedge type=\"diminuendo\"/>",
            "<wedge type=\"stop\"/>",
        ]
    );
    let bar2 = &out
        [out.find("<measure number=\"2\"").unwrap()..out.find("<measure number=\"3\"").unwrap()];
    assert!(bar2.find("<wedge type=\"stop\"/>").unwrap() < bar2.find("<note").unwrap());
}

#[test]
fn overlapping_hairpins_of_two_voices_are_numbered() {
    let out = staff("<< { a''2\\p\\< b''2 | g''1\\f } \\\\ { f''2\\mf\\> f''2 | e''1\\pp } >>");
    let wedges = tags(&out, "wedge");
    assert_eq!(wedges.len(), 4, "{wedges:?}");
    assert!(wedges.contains(&"<wedge type=\"crescendo\"/>".to_string()));
    assert!(wedges.contains(&"<wedge type=\"diminuendo\" number=\"2\"/>".to_string()));
    assert!(wedges.contains(&"<wedge type=\"stop\" number=\"2\"/>".to_string()));
}

#[test]
fn dynamics_inside_markups_stay_dynamics() {
    let out = staff("c''4_\\markup { \\dynamic p \\italic \"dolce\" } d''4_\\markup { \\bracket { \\dynamic f } } e''2");
    // The direction of the first markup (after the starting tempo's).
    let at = out[..out.find("<p/>").unwrap()]
        .rfind("<direction")
        .unwrap();
    let first = &out[at..at + out[at..].find("</direction>").unwrap()];
    assert!(
        first.find("<p/>").unwrap() < first.find("dolce").unwrap(),
        "{first}"
    );
    assert!(first.contains("<words font-style=\"italic\">dolce</words>"));
    assert_eq!(out.matches("<level bracket=\"yes\"").count(), 1);
    assert!(!out.contains("<words>p</words>") && !out.contains(">f</words>"));
}

#[test]
fn compound_ornaments_are_long_mordents_with_hooks() {
    let out = staff("c''4\\prallup d''4\\pralldown e''4\\upmordent f''4\\downmordent | g''4\\downprall a''4\\lineprall b''4\\prallprall c'''4\\prallmordent | d'''4\\upprall e'''4\\prall f'''4\\mordent r4");
    let marks: Vec<String> = tags(&out, "inverted-mordent")
        .into_iter()
        .chain(tags(&out, "mordent"))
        .collect();
    for want in [
        "<inverted-mordent long=\"yes\" departure=\"above\"/>",
        "<inverted-mordent long=\"yes\" departure=\"below\"/>",
        "<mordent long=\"yes\" approach=\"below\"/>",
        "<mordent long=\"yes\" approach=\"above\"/>",
        "<inverted-mordent long=\"yes\" approach=\"above\"/>",
        "<inverted-mordent long=\"yes\"/>",
        "<mordent long=\"yes\"/>",
        "<inverted-mordent long=\"yes\" approach=\"below\"/>",
        "<inverted-mordent/>",
        "<mordent/>",
    ] {
        assert!(marks.iter().any(|m| m == want), "{want} in {marks:?}");
    }
    assert_eq!(marks.len(), 11);
}

#[test]
fn arpeggio_arrows_brackets_and_separate_staves() {
    let out = staff("\\arpeggioArrowUp <c' e'>2\\arpeggio \\arpeggioArrowDown <d' f'>2\\arpeggio | \\arpeggioBracket <c' e' g'>2\\arpeggio \\arpeggioNormal <c' g'>2\\arpeggio");
    assert_eq!(
        tags(&out, "arpeggiate"),
        vec![
            "<arpeggiate direction=\"up\"/>",
            "<arpeggiate direction=\"up\"/>",
            "<arpeggiate direction=\"down\"/>",
            "<arpeggiate direction=\"down\"/>",
            "<arpeggiate/>",
            "<arpeggiate/>",
        ]
    );
    assert_eq!(
        tags(&out, "non-arpeggiate"),
        vec![
            "<non-arpeggiate type=\"bottom\"/>",
            "<non-arpeggiate type=\"top\"/>"
        ]
    );
    let piano = |with: &str| {
        xml(&format!(
            "\\version \"2.24.0\"\n\\language \"english\"\n\\score {{\n\\new PianoStaff {with} << \\new Staff {{ <c'' e''>1\\arpeggio }} \\new Staff {{ \\clef bass <c e>1\\arpeggio }} >>\n\\layout {{}}\n}}\n"
        ))
    };
    assert_eq!(
        tags(&piano(""), "arpeggiate"),
        vec![
            "<arpeggiate number=\"1\"/>",
            "<arpeggiate number=\"1\"/>",
            "<arpeggiate number=\"2\"/>",
            "<arpeggiate number=\"2\"/>",
        ]
    );
    let connected = piano("\\with { connectArpeggios = ##t }");
    assert!(tags(&connected, "arpeggiate")
        .iter()
        .all(|t| t == "<arpeggiate/>"));
    // Two voices of one staff roll separately; a chord rolling alone needs no number.
    let out = staff("<< { <e'' g''>2\\arpeggio <d'' f''>2 } \\\\ { <d' f'>2\\arpeggio <g' b'>2 } >> | <c' e' g'>1\\arpeggio");
    assert_eq!(
        tags(&out, "arpeggiate"),
        vec![
            "<arpeggiate number=\"1\"/>",
            "<arpeggiate number=\"1\"/>",
            "<arpeggiate number=\"2\"/>",
            "<arpeggiate number=\"2\"/>",
            "<arpeggiate/>",
            "<arpeggiate/>",
            "<arpeggiate/>",
        ]
    );
    // An upper staff of two voices next to the lower staff: three rolls, three numbers.
    let out = xml("\\version \"2.24.0\"\n\\language \"english\"\n\\score {\n\\new PianoStaff << \\new Staff << { <e'' g''>1\\arpeggio } \\\\ { <d' f'>1\\arpeggio } >> \\new Staff { \\clef bass <c e>1\\arpeggio } >>\n\\layout {}\n}\n");
    let mut numbers = tags(&out, "arpeggiate");
    numbers.dedup();
    assert_eq!(
        numbers,
        vec![
            "<arpeggiate number=\"1\"/>",
            "<arpeggiate number=\"3\"/>",
            "<arpeggiate number=\"2\"/>",
        ]
    );
}

#[test]
fn pedal_styles_soft_and_sostenuto_pedals() {
    // The bracket style starts its own bracket at E (LilyPond: "cannot find start of piano
    // pedal bracket"); the text-style pedal ends there without a sign.
    let out = staff("c'2\\sustainOn d'2\\sustainOff\\sustainOn | \\set Staff.pedalSustainStyle = #'bracket e'2\\sustainOff\\sustainOn f'2\\sustainOff | \\set Staff.pedalSustainStyle = #'mixed g'2\\sustainOn a'2\\sustainOff |");
    assert_eq!(
        tags(&out, "pedal"),
        vec![
            "<pedal type=\"start\"/>",
            "<pedal type=\"stop\"/>",
            "<pedal type=\"start\"/>",
            "<pedal type=\"stop\" line=\"no\" sign=\"no\"/>",
            "<pedal type=\"start\" line=\"yes\" sign=\"no\"/>",
            "<pedal type=\"stop\" line=\"yes\" sign=\"no\"/>",
            "<pedal type=\"start\" line=\"yes\" sign=\"yes\"/>",
            "<pedal type=\"stop\" line=\"yes\"/>",
        ]
    );
    let out = staff("c'2\\unaCorda d'2\\treCorde | e'2\\sostenutoOn f'2\\sostenutoOff");
    assert_eq!(texts(&out, "words"), vec!["una corda", "tre corde"]);
    assert_eq!(
        pedal_sounds(&out),
        vec![
            "<sound soft-pedal=\"yes\"/>",
            "<sound soft-pedal=\"no\"/>",
            "<sound sostenuto-pedal=\"yes\"/>",
            "<sound sostenuto-pedal=\"no\"/>",
        ]
    );
    // MusicXML 4.0's sostenuto pedal, in its default (mixed) style, numbered apart from the
    // damper pedal.
    assert_eq!(
        tags(&out, "pedal"),
        vec![
            "<pedal type=\"sostenuto\" number=\"2\" line=\"yes\" sign=\"yes\"/>",
            "<pedal type=\"stop\" number=\"2\" line=\"yes\"/>",
        ]
    );
}

/// The `<sound>` start tags of pedals.
fn pedal_sounds(xml: &str) -> Vec<String> {
    tags(xml, "sound")
        .into_iter()
        .filter(|t| t.contains("-pedal="))
        .collect()
}

#[test]
fn una_corda_and_sostenuto_pedal_styles() {
    // Text style: a change of the una corda pedal prints nothing (its change string is
    // empty) and the pedal stays down.
    let out = staff("c'2\\unaCorda d'2\\treCorde\\unaCorda | e'1\\treCorde");
    assert_eq!(texts(&out, "words"), vec!["una corda", "tre corde"]);
    assert_eq!(
        pedal_sounds(&out),
        vec!["<sound soft-pedal=\"yes\"/>", "<sound soft-pedal=\"no\"/>"]
    );
    let out = staff("\\set Staff.pedalUnaCordaStyle = #'bracket c'2\\unaCorda d'2\\treCorde\\unaCorda | \\set Staff.pedalUnaCordaStyle = #'mixed e'1\\treCorde | f'1\\unaCorda | g'1\\treCorde");
    assert_eq!(
        tags(&out, "bracket"),
        vec![
            "<bracket type=\"start\" number=\"1\" line-end=\"up\"/>",
            "<bracket type=\"stop\" number=\"1\" line-end=\"up\"/>",
            "<bracket type=\"start\" number=\"1\" line-end=\"up\"/>",
            "<bracket type=\"stop\" number=\"1\" line-end=\"up\"/>",
            "<bracket type=\"start\" number=\"1\" line-end=\"up\"/>",
            "<bracket type=\"stop\" number=\"1\" line-end=\"up\"/>",
        ]
    );
    assert_eq!(texts(&out, "words"), vec!["una corda"]);
    assert_eq!(pedal_sounds(&out).len(), 4);
    // The sostenuto pedal is a `<pedal>` in every style: the default (mixed) style a sign and
    // a line (a change one notch, without text), the text style a sign and a `*` release, the
    // bracket style the line alone; the una corda pedal's words stay apart.
    let out = staff("c'2\\sostenutoOn d'2\\sostenutoOff\\sostenutoOn | \\set Staff.pedalSostenutoStyle = #'text e'1\\sostenutoOff | \\set Staff.pedalSostenutoStyle = #'bracket f'2\\sostenutoOn\\unaCorda g'2\\sostenutoOff\\sostenutoOn | a'1\\sostenutoOff\\treCorde");
    assert_eq!(texts(&out, "words"), vec!["una corda", "tre corde"]);
    assert_eq!(
        tags(&out, "pedal"),
        vec![
            "<pedal type=\"sostenuto\" number=\"2\" line=\"yes\" sign=\"yes\"/>",
            "<pedal type=\"change\" number=\"2\" line=\"yes\"/>",
            "<pedal type=\"stop\" number=\"2\"/>",
            "<pedal type=\"sostenuto\" number=\"2\" line=\"yes\" sign=\"no\"/>",
            "<pedal type=\"change\" number=\"2\" line=\"yes\" sign=\"no\"/>",
            "<pedal type=\"stop\" number=\"2\" line=\"yes\" sign=\"no\"/>",
        ]
    );
    assert!(tags(&out, "bracket").is_empty());
    assert_eq!(
        pedal_sounds(&out)
            .iter()
            .filter(|t| t.contains("sostenuto-pedal"))
            .count(),
        4
    );
    // \unset returns to the default style.
    let out = staff(
        "\\set Staff.pedalUnaCordaStyle = #'bracket \\unset Staff.pedalUnaCordaStyle c'1\\unaCorda",
    );
    assert_eq!(texts(&out, "words"), vec!["una corda"]);
}

#[test]
fn note_heads_of_techniques() {
    let out = staff("\\palmMuteOn e8 e8 \\palmMuteOff e8 \\deadNote e8 \\deadNotesOn e8 e8 \\deadNotesOff e4 | <c'' g''\\harmonic>2 \\parenthesize c''2");
    assert_eq!(
        texts(&out, "notehead"),
        vec!["triangle", "triangle", "x", "x", "x", "diamond", "normal"]
    );
    assert_eq!(out.matches("<notehead parentheses=\"yes\">").count(), 1);
    // The harmonic mark sits on the touched node only.
    assert_eq!(out.matches("<harmonic/>").count(), 1);
    // LilyPond's harmonic head is hollow at every length; NoteHead.style overrides; slash
    // heads of \improvisationOn print no accidental (it still counts for the measure).
    let out = staff("<c'' g''\\harmonic>4 \\harmonicsOn c''4 c''2 \\harmonicsOff | \\override NoteHead.style = #'harmonic-black c''2 \\once \\override NoteHead.style = #'cross c''4 \\revert NoteHead.style c''4 | \\override Staff.NoteHead.style = #'xcircle c''4 \\override NoteHead.style = #'mensural c''4 \\improvisationOn cs''4 \\improvisationOff c''4 | cs''1 |");
    assert_eq!(
        tags(&out, "notehead"),
        vec![
            "<notehead filled=\"no\">",
            "<notehead filled=\"no\">",
            "<notehead>",
            "<notehead filled=\"yes\">",
            "<notehead>",
            "<notehead>",
            "<notehead>",
        ]
    );
    assert_eq!(
        texts(&out, "notehead"),
        vec!["diamond", "diamond", "diamond", "diamond", "x", "circle-x", "slash"]
    );
    assert_eq!(texts(&out, "accidental"), vec!["natural", "sharp"]);
}

#[test]
fn text_spans_and_text_crescendos() {
    let out = staff("\\set crescendoText = \\markup { \"cresc. poco\" } \\set crescendoSpanner = #'text c'2\\p\\< d'2 | e'1\\f | \\dimTextDecresc f'2\\> e'2 | d'1\\p | \\crescHairpin c'1\\< | d'1\\! |");
    assert_eq!(texts(&out, "words"), vec!["cresc. poco", "decresc."]);
    assert_eq!(
        tags(&out, "words")
            .iter()
            .filter(|w| w.contains("italic"))
            .count(),
        2
    );
    assert_eq!(
        tags(&out, "dashes"),
        vec![
            "<dashes type=\"start\"/>",
            "<dashes type=\"stop\"/>",
            "<dashes type=\"start\"/>",
            "<dashes type=\"stop\"/>",
        ]
    );
    assert_eq!(tags(&out, "wedge").len(), 2);
}

#[test]
fn a_swing_equation_is_a_metric_relation() {
    let out =
        staff("\\tempo \\markup { \\rhythm { 8[ 8] } = \\rhythm { \\tuplet 3/2 { 4 8 } } } c'1");
    assert_eq!(
        texts(&out, "metronome-type"),
        vec!["eighth", "eighth", "quarter", "eighth"]
    );
    assert_eq!(texts(&out, "metronome-relation"), vec!["equals"]);
    assert_eq!(texts(&out, "metronome-beam"), vec!["begin", "end"]);
    assert_eq!(
        tags(&out, "metronome-tuplet"),
        vec![
            "<metronome-tuplet type=\"start\" bracket=\"yes\">",
            "<metronome-tuplet type=\"stop\" bracket=\"yes\">",
        ]
    );
    // No tempo of its own: only the MIDI's starting tempo, an unprinted metronome mark before
    // the relation's.
    assert!(!out.contains("<words"));
    assert_eq!(tags(&out, "sound"), vec!["<sound tempo=\"60\"/>"]);
    assert_eq!(
        tags(&out, "metronome"),
        vec!["<metronome print-object=\"no\">", "<metronome>"]
    );
}

#[test]
fn trills_name_their_auxiliary_and_chain() {
    let out = staff("\\pitchedTrill e''2\\startTrillSpan fs'' d''2\\stopTrillSpan | \\key d \\major \\pitchedTrill e''2\\startTrillSpan fs'' d''2\\stopTrillSpan | b'4\\startTrillSpan cs''4\\startTrillSpan d''2\\stopTrillSpan");
    // F sharp needs its sign in C major, not in D major; the auxiliary is no note.
    assert_eq!(texts(&out, "accidental-mark"), vec!["sharp"]);
    assert_eq!(
        out.matches("<note>").count() + out.matches("<note ").count(),
        7
    );
    let lines: Vec<String> = tags(&out, "wavy-line")
        .iter()
        .map(|t| t.split('"').nth(1).unwrap().to_string())
        .collect();
    assert_eq!(
        lines,
        vec!["start", "stop", "start", "stop", "start", "stop", "start", "stop"]
    );
}

#[test]
fn falls_doits_and_straight_glissandos() {
    let out = staff("c''2\\bendAfter #-4 e''2\\bendAfter #+4 | c'2\\glissando e'2");
    assert_eq!(out.matches("<falloff/>").count(), 1);
    assert_eq!(out.matches("<doit/>").count(), 1);
    assert_eq!(
        tags(&out, "glissando"),
        vec![
            "<glissando type=\"start\" number=\"1\" line-type=\"solid\"/>",
            "<glissando type=\"stop\" number=\"1\" line-type=\"solid\"/>",
        ]
    );
}

#[test]
fn let_ring_ties_every_head_where_its_note_ends() {
    // `<tied type="let-ring"/>` on the note (every member of a chord, the last piece of a note
    // cut at a bar line), never a tie onwards.
    let out = staff(
        "c'2\\laissezVibrer d'2 | <c' e' g'>4\\laissezVibrer r2. | f'2. g'2\\laissezVibrer r4 |",
    );
    assert_eq!(
        tags(&out, "tied"),
        vec!["<tied type=\"let-ring\"/>"; 4]
            .into_iter()
            .chain([
                "<tied type=\"start\"/>",
                "<tied type=\"stop\"/>",
                "<tied type=\"let-ring\"/>",
            ])
            .collect::<Vec<_>>()
    );
    // Only the cut note's own tie sounds.
    assert_eq!(out.matches("<tie type=").count(), 2);
}

#[test]
fn half_ties_belong_to_the_written_chord_head_and_keep_their_side() {
    let out = staff("<c'^\\laissezVibrer e'>2 <c'_\\repeatTie e'>2");
    let notes: Vec<_> = out
        .split("<note>")
        .skip(1)
        .map(|s| s.split("</note>").next().unwrap())
        .collect();
    assert_eq!(
        tags(notes[0], "tied"),
        ["<tied type=\"let-ring\" orientation=\"over\"/>"]
    );
    assert!(tags(notes[1], "tied").is_empty());
    assert_eq!(
        tags(notes[2], "tied"),
        [
            "<tied type=\"start\" orientation=\"under\" number=\"2\"/>",
            "<tied type=\"stop\" orientation=\"under\" number=\"2\"/>"
        ]
    );
    assert!(tags(notes[3], "tied").is_empty());
}

#[test]
fn a_real_tie_and_an_incoming_half_tie_are_both_notated_but_sound_once() {
    let out = staff("<c'~ e'>2 <c' e'>2\\repeatTie");
    let notes: Vec<_> = out
        .split("<note>")
        .skip(1)
        .map(|s| s.split("</note>").next().unwrap())
        .collect();
    assert_eq!(tags(notes[0], "tie"), ["<tie type=\"start\"/>"]);
    assert_eq!(tags(notes[2], "tie"), ["<tie type=\"stop\"/>"]);
    assert_eq!(
        tags(notes[2], "tied"),
        [
            "<tied type=\"stop\"/>",
            "<tied type=\"start\" number=\"2\"/>",
            "<tied type=\"stop\" number=\"2\"/>"
        ]
    );
    assert_eq!(
        tags(notes[3], "tied"),
        [
            "<tied type=\"start\" number=\"2\"/>",
            "<tied type=\"stop\" number=\"2\"/>"
        ]
    );
}

#[test]
fn a_real_outgoing_tie_does_not_erase_a_written_let_ring_half_tie() {
    let out = staff("<c'~\\laissezVibrer e'>2 <c' e'>2");
    assert_eq!(
        tags(&out, "tied"),
        [
            "<tied type=\"start\"/>",
            "<tied type=\"let-ring\"/>",
            "<tied type=\"stop\"/>"
        ]
    );
    assert_eq!(
        tags(&out, "tie"),
        ["<tie type=\"start\"/>", "<tie type=\"stop\"/>"]
    );
}

#[test]
fn repeat_tie_does_not_override_the_real_ties_accidental_suppression() {
    let tied = staff("cs'1~ | cs'1\\repeatTie");
    let attacked = staff("cs'1 | cs'1\\repeatTie");
    assert_eq!(texts(&tied, "accidental"), ["sharp"]);
    assert_eq!(texts(&attacked, "accidental"), ["sharp", "sharp"]);
}

#[test]
fn text_spans_without_text_and_their_side() {
    // A span without a text is the dashed line alone; \textSpannerDown puts spans below.
    let out = staff("c'4\\startTextSpan d'4 e'4 f'4\\stopTextSpan | \\textSpannerDown \\override TextSpanner.bound-details.left.text = \"rit.\" g'2\\startTextSpan a'2\\stopTextSpan | \\textSpannerNeutral b'2\\startTextSpan c''2\\stopTextSpan |");
    assert_eq!(texts(&out, "words"), vec!["rit.", "rit."]);
    assert_eq!(
        tags(&out, "dashes"),
        vec![
            "<dashes type=\"start\"/>",
            "<dashes type=\"stop\"/>",
            "<dashes type=\"start\"/>",
            "<dashes type=\"stop\"/>",
            "<dashes type=\"start\"/>",
            "<dashes type=\"stop\"/>",
        ]
    );
    let starts: Vec<String> = out
        .split("</direction>")
        .filter(|d| d.contains("<dashes type=\"start\""))
        .filter_map(|d| tags(d, "direction").pop())
        .collect();
    assert_eq!(
        starts,
        vec![
            "<direction placement=\"above\">",
            "<direction placement=\"below\">",
            "<direction placement=\"above\">",
        ]
    );
}

#[test]
fn text_span_right_text_follows_the_dashes() {
    // bound-details.right.text is written after the dashes stop, italic and on the span's
    // side; a \once right text belongs to the next span only.
    let out = staff("\\override TextSpanner.bound-details.left.text = \"rit.\" \\once \\override TextSpanner.bound-details.right.text = \\markup { \"a tempo\" } c'2_\\startTextSpan d'2 | e'1\\stopTextSpan | f'2\\startTextSpan g'2\\stopTextSpan |");
    assert_eq!(texts(&out, "words"), vec!["rit.", "a tempo", "rit."]);
    let dirs: Vec<&str> = out.split("</direction>").collect();
    let end = dirs
        .iter()
        .position(|d| d.contains("a tempo"))
        .expect("right text");
    assert!(dirs[end - 1].contains("<dashes type=\"stop\"/>"), "{out}");
    assert!(
        dirs[end].contains("<direction placement=\"below\">"),
        "{out}"
    );
    assert!(
        dirs[end].contains("<words font-style=\"italic\">a tempo</words>"),
        "{out}"
    );
}

#[test]
fn espressivo_is_a_soft_accent() {
    // The swell sign is MusicXML's soft accent (4.0); other Gregorian scripts stay named.
    let out = staff("c'4\\espressivo <d' b'>4\\espressivo e'4\\accentus f'4");
    assert_eq!(tags(&out, "soft-accent"), vec!["<soft-accent/>"; 2]);
    assert_eq!(texts(&out, "other-articulation"), vec!["accentus"]);
    assert!(!out.contains("espressivo"));
}
