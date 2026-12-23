//! One small MusicXML document per feature, converted; the .mscx is checked for the elements
//! MuseScore needs (whitespace between tags removed, so sequences read as written).

use ariolos_mscz::{convert, convert_package, zip, Code};

const ATTR: &str = "<attributes><divisions>4</divisions><key><fifths>0</fifths><mode>major</mode></key>\
    <time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>";

const PIANO: &str = "<score-part id=\"P1\"><part-name></part-name><score-instrument id=\"P1-I1\">\
    <instrument-name>acoustic grand</instrument-name><instrument-sound>keyboard.piano</instrument-sound>\
    </score-instrument><midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>1</midi-program>\
    </midi-instrument></score-part>";

fn doc(head: &str, list: &str, parts: &[&[String]]) -> String {
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\">{head}<part-list>{list}</part-list>"
    );
    for (i, measures) in parts.iter().enumerate() {
        s.push_str(&format!("<part id=\"P{}\">", i + 1));
        for (k, m) in measures.iter().enumerate() {
            s.push_str(&format!("<measure number=\"{}\">{m}</measure>", k + 1));
        }
        s.push_str("</part>");
    }
    s.push_str("</score-partwise>");
    s
}

/// A one-part piano score: the first measure starts with the attributes.
fn piano(measures: &[&str]) -> String {
    let ms: Vec<String> = measures
        .iter()
        .enumerate()
        .map(|(i, m)| {
            if i == 0 {
                format!("{ATTR}{m}")
            } else {
                m.to_string()
            }
        })
        .collect();
    doc("", PIANO, &[&ms])
}

fn n(step: &str, octave: u8, dur: u32, ty: &str) -> String {
    format!(
        "<note><pitch><step>{step}</step><octave>{octave}</octave></pitch><duration>{dur}</duration>\
         <voice>1</voice><type>{ty}</type></note>"
    )
}

fn with(note: &str, inner: &str) -> String {
    note.replace("</note>", &format!("{inner}</note>"))
}

fn whole(step: &str) -> String {
    n(step, 4, 16, "whole")
}

/// The .mscx without the whitespace between tags.
fn mscx(xml: &str) -> String {
    let p = convert_package(xml).unwrap_or_else(|e| panic!("refused: {e}"));
    flat(&p.mscx)
}

fn flat(s: &str) -> String {
    let mut out = String::new();
    for line in s.lines() {
        let t = line.trim_start();
        if !(out.is_empty() || out.ends_with('>') && t.starts_with('<')) {
            out.push('\n');
        }
        out.push_str(t);
    }
    out
}

fn refused(xml: &str) -> Code {
    match convert_package(xml) {
        Ok(_) => panic!("converted"),
        Err(r) => r.code,
    }
}

#[track_caller]
fn has(hay: &str, needle: &str) {
    assert!(hay.contains(needle), "missing {needle}\nin {hay}");
}

/// The playback rows every instrument carries: `singleNoteDynamics` 0 for sounds that do
/// not sustain, then the articulation table.
fn playback(sustained: bool) -> String {
    let rows = [
        ("", 100, 100),
        (" name=\"staccatissimo\"", 100, 25),
        (" name=\"staccato\"", 100, 50),
        (" name=\"portato\"", 100, 75),
        (" name=\"tenuto\"", 100, 100),
        (" name=\"marcato\"", 130, 67),
        (" name=\"accent\"", 120, 100),
    ];
    let mut s = String::new();
    if !sustained {
        s.push_str("<singleNoteDynamics>0</singleNoteDynamics>");
    }
    for (name, v, g) in rows {
        s.push_str(&format!(
            "<Articulation{name}><velocity>{v}</velocity><gateTime>{g}</gateTime></Articulation>"
        ));
    }
    s
}

#[test]
fn minimal_score_has_the_required_skeleton() {
    let x = mscx(&piano(&[&whole("C")]));
    has(
        &x,
        "<museScore version=\"4.60\"><Score><Division>480</Division><Part id=\"1\">",
    );
    has(&x, &format!("<Instrument id=\"piano\"><trackName>acoustic grand</trackName><instrumentId>keyboard.piano</instrumentId>{}<Channel><program value=\"0\"/></Channel></Instrument>", playback(false)));
    has(&x, "<Staff id=\"1\"><Measure><voice><Clef><concertClefType>G</concertClefType><transposingClefType>G</transposingClefType><isHeader>1</isHeader></Clef><KeySig><concertKey>0</concertKey><mode>major</mode></KeySig><TimeSig><sigN>4</sigN><sigD>4</sigD></TimeSig>");
    has(&x, "<Chord><durationType>whole</durationType><Note><pitch>60</pitch><tpc>14</tpc></Note></Chord><BarLine></BarLine></voice></Measure></Staff>");
}

#[test]
fn spelling_follows_step_and_alter_with_user_accidentals_where_needed() {
    let fs = n("F", 4, 4, "quarter").replace("<step>F</step>", "<step>F</step><alter>1</alter>");
    let printed = with(&fs, "<accidental>sharp</accidental>");
    let bb = n("B", 4, 4, "quarter").replace("<step>B</step>", "<step>B</step><alter>-1</alter>");
    let cautious = with(
        &n("C", 5, 4, "quarter"),
        "<accidental cautionary=\"yes\" parentheses=\"yes\">natural</accidental>",
    );
    let x = mscx(&piano(&[&format!("{printed}{printed}{bb}{cautious}")]));
    // The second F# needs no sign by MuseScore's rule, so its printed sign is a user one.
    has(&x, "<Note><pitch>66</pitch><tpc>20</tpc></Note>");
    has(&x, "<Note><Accidental><subtype>accidentalSharp</subtype><role>1</role></Accidental><pitch>66</pitch><tpc>20</tpc></Note>");
    has(&x, "<pitch>70</pitch><tpc>12</tpc>");
    has(&x, "<Accidental><subtype>accidentalNatural</subtype><role>1</role><bracket>1</bracket></Accidental><pitch>72</pitch><tpc>14</tpc>");
}

#[test]
fn transposing_parts_write_concert_pitch_with_written_spelling() {
    let list = "<score-part id=\"P1\"><part-name>Clarinet</part-name><part-abbreviation>Cl.</part-abbreviation>\
        <score-instrument id=\"P1-I1\"><instrument-name>clarinet</instrument-name>\
        <instrument-sound>wind.reed.clarinet</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>72</midi-program></midi-instrument></score-part>";
    let attr = ATTR
        .replace("<fifths>0</fifths>", "<fifths>2</fifths>")
        .replace(
            "</clef>",
            "</clef><transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose>",
        );
    let m = vec![format!("{attr}{}", whole("D"))];
    let x = mscx(&doc("", list, &[&m]));
    has(&x, &format!("<Instrument id=\"bb-clarinet\"><longName>Clarinet</longName><shortName>Cl.</shortName><trackName>clarinet</trackName><transposeDiatonic>-1</transposeDiatonic><transposeChromatic>-2</transposeChromatic><instrumentId>wind.reed.clarinet</instrumentId>{}<Channel><program value=\"71\"/></Channel>", playback(true)));
    has(
        &x,
        "<KeySig><concertKey>0</concertKey><actualKey>2</actualKey><mode>major</mode></KeySig>",
    );
    has(
        &x,
        "<Note><pitch>60</pitch><tpc>14</tpc><tpc2>16</tpc2></Note>",
    );
}

#[test]
fn sounds_without_a_gm_program_keep_their_identity_and_the_written_transposition() {
    // `%@instrument wind.reed.clarinet.bass` over `midiInstrument = "clarinet"`: the exporter
    // changes the sound alone; program, names and transposition are the part's.
    let list = |sound: &str| {
        format!(
            "<score-part id=\"P1\"><part-name>Bass Clarinet</part-name><part-abbreviation>B. Cl.</part-abbreviation>\
             <score-instrument id=\"P1-I1\"><instrument-name>clarinet</instrument-name>\
             <instrument-sound>{sound}</instrument-sound></score-instrument>\
             <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>72</midi-program></midi-instrument></score-part>"
        )
    };
    // At concert pitch: no transposition written, the notes as they sound.
    let m = vec![format!("{ATTR}{}", whole("D"))];
    let x = mscx(&doc("", &list("wind.reed.clarinet.bass"), &[&m]));
    has(&x, &format!("<Instrument id=\"bass-clarinet\"><longName>Bass Clarinet</longName><shortName>B. Cl.</shortName><trackName>clarinet</trackName><instrumentId>wind.reed.clarinet.bass</instrumentId>{}<Channel><program value=\"71\"/></Channel>", playback(true)));
    has(&x, "<Note><pitch>62</pitch><tpc>16</tpc></Note>");
    // With a transposition no clarinet row names (a ninth and an octave down), the same
    // template; the notes sound where the MusicXML says.
    let low = ATTR.replace(
        "</clef>",
        "</clef><transpose><diatonic>-1</diatonic><chromatic>-2</chromatic><octave-change>-2</octave-change></transpose>",
    );
    let m = vec![format!("{low}{}", whole("D"))];
    let x = mscx(&doc("", &list("wind.reed.clarinet.bass"), &[&m]));
    has(&x, "<Instrument id=\"bass-clarinet\"><longName>Bass Clarinet</longName><shortName>B. Cl.</shortName><trackName>clarinet</trackName><transposeDiatonic>-15</transposeDiatonic><transposeChromatic>-26</transposeChromatic><instrumentId>wind.reed.clarinet.bass</instrumentId>");
    has(&x, "<Note><pitch>36</pitch>");
    assert_eq!(
        refused(&doc("", &list("wind.reed.clarinet"), &[&m])),
        Code::InstrumentUnmapped
    );
    for (sound, id) in [
        ("brass.trombone.bass", "bass-trombone"),
        ("wind.reed.contrabassoon", "contrabassoon"),
        ("wind.flutes.flute.alto", "alto-flute"),
        ("wind.flutes.flute.bass", "bass-flute"),
    ] {
        let m = vec![format!("{ATTR}{}", whole("D"))];
        let x = mscx(&doc("", &list(sound), &[&m]));
        has(
            &x,
            &format!("<Instrument id=\"{id}\"><longName>Bass Clarinet</longName>"),
        );
        has(&x, &format!("<instrumentId>{sound}</instrumentId>"));
        has(&x, "<Note><pitch>62</pitch><tpc>16</tpc></Note>");
    }
}

#[test]
fn an_annotated_sound_without_a_template_keeps_the_template_of_its_midi_instrument() {
    // `%@instrument <id>` over `midiInstrument = "choir aahs"`: the id is free, so one
    // without a row must not refuse the score.
    let list = |sound: &str| {
        format!(
            "<score-part id=\"P1\"><part-name>Alto</part-name>\
             <score-instrument id=\"P1-I1\"><instrument-name>choir aahs</instrument-name>\
             <instrument-sound>{sound}</instrument-sound></score-instrument>\
             <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>53</midi-program></midi-instrument></score-part>"
        )
    };
    let m = vec![format!("{ATTR}{}", whole("D"))];
    let plain = mscx(&doc("", &list("voice.aa"), &[&m]));
    has(&plain, "<Instrument id=\"voice\"><longName>Alto</longName><trackName>choir aahs</trackName><instrumentId>voice.aa</instrumentId>");
    for (sound, id) in [
        ("voice.child", "voice"),
        ("pluck.guitar.12-string", "voice"),
        ("voice.alto", "alto"),
        ("wind.reed.clarinet.a", "a-clarinet"),
    ] {
        let x = mscx(&doc("", &list(sound), &[&m]));
        has(&x, &format!("<Instrument id=\"{id}\"><longName>Alto</longName><trackName>choir aahs</trackName><instrumentId>{sound}</instrumentId>"));
        // The template id and the sound id are the only differences.
        let same = x
            .replace(&format!("id=\"{id}\""), "id=\"voice\"")
            .replace(sound, "voice.aa");
        assert_eq!(same, plain, "{sound}");
    }
}

#[test]
fn pickups_are_short_irregular_measures_and_measure_rests_keep_their_length() {
    let pickup = format!("{ATTR}{}", n("G", 4, 4, "quarter"));
    let ms = vec![
        pickup,
        "<note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>".into(),
    ];
    let xml = doc("", PIANO, &[&ms]).replace(
        "<measure number=\"1\">",
        "<measure number=\"0\" implicit=\"yes\">",
    );
    let x = mscx(&xml);
    has(&x, "<Measure len=\"1/4\"><irregular>1</irregular><voice>");
    has(
        &x,
        "<Rest><durationType>measure</durationType><duration>1/1</duration></Rest>",
    );
}

#[test]
fn later_voices_start_with_a_location_and_gaps_of_voice_one_are_invisible_rests() {
    let v2 = n("C", 4, 4, "quarter").replace("<voice>1</voice>", "<voice>2</voice>");
    let m = format!(
        "{}{}<backup><duration>8</duration></backup><forward><duration>12</duration></forward>{v2}",
        n("E", 5, 4, "quarter"),
        n("D", 5, 4, "quarter")
    );
    let x = mscx(&piano(&[&m]));
    // Voice 1 ends at the half: an invisible half rest fills it.
    has(&x, "<Rest><visible>0</visible><durationType>half</durationType></Rest><BarLine></BarLine></voice><voice><location><fractions>3/4</fractions></location><Chord><durationType>quarter</durationType><Note><pitch>60</pitch>");
}

#[test]
fn tuplets_open_and_close_around_their_notes() {
    let t = |s: &str, side: &str| {
        let base = n(s, 5, 2, "eighth").replace(
            "<type>eighth</type>",
            "<type>eighth</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>",
        );
        if side.is_empty() {
            base
        } else {
            with(
                &base,
                &format!("<notations><tuplet type=\"{side}\"/></notations>"),
            )
        }
    };
    let m = format!(
        "{}{}{}{}",
        t("C", "start"),
        t("D", ""),
        t("E", "stop"),
        n("C", 5, 12, "half").replace("<type>half</type>", "<type>half</type><dot/>")
    );
    let xml = piano(&[&m])
        .replace("<divisions>4</divisions>", "<divisions>6</divisions>")
        .replace("<duration>12</duration>", "<duration>18</duration>");
    let x = mscx(&xml);
    has(&x, "<Tuplet><normalNotes>2</normalNotes><actualNotes>3</actualNotes><baseNote>eighth</baseNote></Tuplet><Chord><BeamMode>no</BeamMode><durationType>eighth</durationType>");
    has(&x, "<pitch>76</pitch><tpc>18</tpc></Note></Chord><endTuplet/><Chord><dots>1</dots><durationType>half</durationType>");
}

#[test]
fn hidden_skips_after_a_tuplet_bracket_form_a_hidden_tuplet() {
    // \tuplet 3/2 { f'4. s4. }: the bracket covers the note; the skip is a hidden tuplet.
    let tm = "<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>";
    let f = format!(
        "<note><pitch><step>F</step><octave>4</octave></pitch><duration>6</duration><voice>1</voice>\
         <type>quarter</type><dot/>{tm}<notations><tuplet type=\"start\"/><tuplet type=\"stop\"/></notations></note>"
    );
    let skip = format!(
        "<note print-object=\"no\"><rest/><duration>6</duration><voice>1</voice><type>quarter</type><dot/>{tm}</note>"
    );
    let xml = piano(&[&format!("{f}{skip}{}", n("C", 5, 12, "half"))])
        .replace("<divisions>4</divisions>", "<divisions>6</divisions>");
    let x = mscx(&xml);
    has(&x, "<Tuplet><normalNotes>2</normalNotes><actualNotes>3</actualNotes><baseNote>eighth</baseNote></Tuplet><Chord><dots>1</dots><durationType>quarter</durationType>");
    has(&x, "<Tuplet><normalNotes>2</normalNotes><actualNotes>3</actualNotes><baseNote>eighth</baseNote><visible>0</visible></Tuplet><Rest><visible>0</visible><dots>1</dots><durationType>quarter</durationType></Rest><endTuplet/>");
}

#[test]
fn beams_follow_the_exporter() {
    let b = |s: &str, ty: &str, dur: u32, beams: &str| with(&n(s, 5, dur, ty), beams);
    let m = format!(
        "{}{}{}{}{}{}",
        b("C", "eighth", 2, "<beam number=\"1\">begin</beam>"),
        b(
            "D",
            "16th",
            1,
            "<beam number=\"1\">continue</beam><beam number=\"2\">begin</beam>"
        ),
        b(
            "E",
            "16th",
            1,
            "<beam number=\"1\">end</beam><beam number=\"2\">end</beam>"
        ),
        b("F", "eighth", 2, ""),
        n("G", 5, 6, "quarter").replace("<type>quarter</type>", "<type>quarter</type><dot/>"),
        n("A", 5, 4, "quarter")
    );
    let x = mscx(&piano(&[&m]));
    has(
        &x,
        "<BeamMode>begin</BeamMode><durationType>eighth</durationType>",
    );
    has(
        &x,
        "<BeamMode>begin16</BeamMode><durationType>16th</durationType>",
    );
    has(
        &x,
        "<BeamMode>mid</BeamMode><durationType>16th</durationType>",
    );
    has(
        &x,
        "<BeamMode>no</BeamMode><durationType>eighth</durationType>",
    );
    has(
        &x,
        "<Chord><dots>1</dots><durationType>quarter</durationType>",
    );
}

#[test]
fn graces_precede_their_principal_note_after_graces_too() {
    let grace = |s: &str, attrs: &str, ty: &str| {
        format!(
            "<note><grace{attrs}/><pitch><step>{s}</step><octave>5</octave></pitch><voice>1</voice><type>{ty}</type></note>"
        )
    };
    let m = format!(
        "{}{}{}{}",
        grace("D", " slash=\"yes\"", "eighth"),
        n("C", 5, 8, "half"),
        grace("B", " steal-time-previous=\"25\"", "16th"),
        n("C", 5, 8, "half")
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<Chord><BeamMode>no</BeamMode><durationType>eighth</durationType><acciaccatura/><Note><pitch>74</pitch>");
    // The after-grace of the first half note is written before it, after the acciaccatura.
    has(&x, "<acciaccatura/><Note><pitch>74</pitch><tpc>16</tpc></Note></Chord><Chord><BeamMode>no</BeamMode><durationType>16th</durationType><grace16after/><Note><pitch>83</pitch>");
}

#[test]
fn after_graces_are_written_last_to_first() {
    // `\afterGrace c''2. { d''16[ e''16] }`: MuseScore stores after-graces reversed (its
    // import writes e'' then d'') and reads ours that way.
    let after = |s: &str, beam: &str| {
        format!(
            "<note><grace steal-time-previous=\"25\"/><pitch><step>{s}</step><octave>5</octave></pitch>\
             <voice>1</voice><type>16th</type><beam number=\"1\">{beam}</beam></note>"
        )
    };
    let m = format!(
        "{}{}{}{}",
        n("C", 5, 12, "half").replace("<type>half</type>", "<type>half</type><dot/>"),
        after("D", "begin"),
        after("E", "end"),
        "<note><rest/><duration>4</duration><voice>1</voice><type>quarter</type></note>"
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<Chord><BeamMode>mid</BeamMode><durationType>16th</durationType><grace16after/><Note><pitch>76</pitch><tpc>18</tpc></Note></Chord>\
        <Chord><BeamMode>begin</BeamMode><durationType>16th</durationType><grace16after/><Note><pitch>74</pitch><tpc>16</tpc></Note></Chord>\
        <Chord><dots>1</dots><durationType>half</durationType><Note><pitch>72</pitch>");
}

#[test]
fn ties_and_slurs_locate_their_ends_relative_to_their_starts() {
    let tied = with(&n("G", 4, 8, "half"), "<tie type=\"start\"/><notations><tied type=\"start\"/><slur type=\"start\" number=\"1\"/></notations>");
    let end = with(&n("G", 4, 8, "half"), "<tie type=\"stop\"/><notations><tied type=\"stop\"/><slur type=\"stop\" number=\"1\"/></notations>");
    let x = mscx(&piano(&[
        &format!("{}{tied}", n("C", 4, 8, "half")),
        &format!("{end}{}", n("E", 4, 8, "half")),
    ]));
    has(&x, "<Spanner type=\"Slur\"><Slur/><next><location><measures>1</measures><fractions>-1/2</fractions></location></next></Spanner><Note><Spanner type=\"Tie\"><Tie/><next><location><measures>1</measures><fractions>-1/2</fractions></location></next></Spanner><pitch>67</pitch>");
    has(&x, "<Spanner type=\"Slur\"><prev><location><measures>-1</measures><fractions>1/2</fractions></location></prev></Spanner><Note><Spanner type=\"Tie\"><prev><location><measures>-1</measures><fractions>1/2</fractions></location></prev></Spanner><pitch>67</pitch>");
}

fn dir(inner: &str, extra: &str) -> String {
    format!("<direction placement=\"below\"><direction-type>{inner}</direction-type>{extra}</direction>")
}

#[test]
fn dynamics_and_hairpins_with_their_velocity_and_barline_end() {
    let m1 = format!(
        "{}{}{}",
        dir("<dynamics><p/></dynamics>", "<sound dynamics=\"54.49\"/>"),
        dir("<wedge type=\"crescendo\"/>", ""),
        whole("C")
    );
    let m2 = format!("{}{}", dir("<wedge type=\"stop\"/>", ""), whole("D"));
    let x = mscx(&piano(&[&m1, &m2]));
    has(&x, "<Dynamic><subtype>p</subtype><velocity>49</velocity></Dynamic><Spanner type=\"HairPin\"><HairPin><subtype>0</subtype></HairPin><next><location><measures>1</measures></location></next></Spanner><Chord>");
    has(&x, "<Measure><voice><Spanner type=\"HairPin\"><prev><location><measures>-1</measures></location></prev></Spanner><Chord>");
}

#[test]
fn text_crescendos_are_hairpin_lines_and_other_lines_text_lines() {
    let m = format!(
        "{}{}{}{}{}{}",
        dir("<dashes type=\"start\"/>", ""),
        dir("<words font-style=\"italic\">cresc.</words>", ""),
        n("C", 5, 8, "half"),
        dir("<dashes type=\"stop\"/>", ""),
        n("D", 5, 8, "half"),
        ""
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<Spanner type=\"HairPin\"><HairPin><subtype>2</subtype><beginText>cresc.</beginText></HairPin><next><location><fractions>1/2</fractions></location></next></Spanner>");
    assert!(!x.contains("<Expression>"));
}

#[test]
fn diminuendo_lines_and_text_spanner_texts() {
    // `\decresc`: "decresc." contains "cresc" but is a diminuendo line.
    let m1 = format!(
        "{}{}{}{}",
        dir("<words font-style=\"italic\">decresc.</words>", ""),
        dir("<dashes type=\"start\"/>", ""),
        n("C", 5, 8, "half"),
        dir("<dashes type=\"stop\"/>", "") + &n("D", 5, 8, "half")
    );
    let x = mscx(&piano(&[&m1]));
    has(&x, "<Spanner type=\"HairPin\"><HairPin><subtype>3</subtype><beginText>decresc.</beginText></HairPin>");
    assert!(!x.contains("<Expression>"), "{x}");

    // A TextSpanner's left text in the line's own direction, above.
    let own = |text: &str| {
        format!(
            "<direction placement=\"above\"><direction-type><words font-style=\"italic\">{text}</words></direction-type>\
             <direction-type><dashes type=\"start\"/></direction-type></direction>"
        )
    };
    let stop = "<direction><direction-type><dashes type=\"stop\"/></direction-type></direction>";
    let x = mscx(&piano(&[
        &format!("{}{}", own("rit."), whole("C")),
        &format!("{stop}{}{}", own("cresc."), whole("D")),
        &format!("{stop}{}", whole("E")),
    ]));
    has(&x, "<Spanner type=\"TextLine\"><TextLine><beginText>rit.</beginText><lineStyle>dashed</lineStyle></TextLine><next><location><measures>1</measures></location></next></Spanner>");
    has(&x, "<Spanner type=\"HairPin\"><HairPin><subtype>2</subtype><beginText>cresc.</beginText><direction>up</direction></HairPin>");
    assert!(
        !x.contains("<StaffText>") && !x.contains("<Expression>"),
        "{x}"
    );
}

#[test]
fn pedals_change_with_hooks() {
    let m = format!(
        "{}{}{}{}{}",
        dir("<pedal type=\"start\" line=\"yes\" sign=\"no\"/>", ""),
        n("C", 4, 8, "half"),
        dir("<pedal type=\"change\" line=\"yes\" sign=\"no\"/>", ""),
        n("D", 4, 8, "half"),
        ""
    );
    let m2 = format!(
        "{}{}",
        dir("<pedal type=\"stop\" line=\"yes\" sign=\"no\"/>", ""),
        whole("E")
    );
    let x = mscx(&piano(&[&m, &m2]));
    has(
        &x,
        "<Pedal><endHookType>2</endHookType><beginHookType>1</beginHookType></Pedal>",
    );
    has(
        &x,
        "<Pedal><endHookType>1</endHookType><beginHookType>2</beginHookType></Pedal>",
    );
}

#[test]
fn octave_lines_trills_and_glissandi() {
    let m = format!(
        "{}{}{}{}",
        dir("<octave-shift type=\"down\" size=\"8\"/>", ""),
        with(&n("C", 6, 8, "half"), "<notations><ornaments><trill-mark/><wavy-line type=\"start\" number=\"1\"/></ornaments><glissando type=\"start\" number=\"1\" line-type=\"solid\"/></notations>"),
        with(&n("G", 6, 8, "half"), "<notations><ornaments><wavy-line type=\"stop\" number=\"1\"/></ornaments><glissando type=\"stop\" number=\"1\" line-type=\"solid\"/></notations>"),
        dir("<octave-shift type=\"stop\" size=\"8\"/>", "")
    );
    let x = mscx(&piano(&[&m, &whole("C")]));
    has(&x, "<Spanner type=\"Ottava\"><Ottava><subtype>8va</subtype></Ottava><next><location><measures>1</measures></location></next></Spanner>");
    // The trill line ends where its stop note G begins, as the glissando does.
    has(&x, "<Spanner type=\"Trill\"><Trill><subtype>trill</subtype><Ornament><subtype>noSym</subtype></Ornament></Trill><next><location><fractions>1/2</fractions></location></next></Spanner>");
    has(&x, "<pitch>72</pitch><tpc>14</tpc><Spanner type=\"Glissando\"><Glissando><text></text><diagonal>1</diagonal></Glissando><next><location><fractions>1/2</fractions></location></next></Spanner>");
    assert!(
        !x.contains("ornamentTrill"),
        "the trill line carries the sign"
    );
}

#[test]
fn repeats_and_voltas() {
    let fwd = "<barline location=\"left\"><bar-style>heavy-light</bar-style><repeat direction=\"forward\"/></barline>";
    let e1 = "<barline location=\"left\"><ending number=\"1\" type=\"start\">1.</ending></barline>";
    let e1_end = "<barline location=\"right\"><bar-style>light-heavy</bar-style><ending number=\"1\" type=\"stop\"/><repeat direction=\"backward\"/></barline>";
    let e2 = "<barline location=\"left\"><ending number=\"2\" type=\"start\">2.</ending></barline>";
    let e2_end = "<barline location=\"right\"><bar-style>light-heavy</bar-style><ending number=\"2\" type=\"discontinue\"/></barline>";
    let x = mscx(&piano(&[
        &format!("{fwd}{}", whole("C")),
        &format!("{e1}{}{e1_end}", whole("D")),
        &format!("{e2}{}{e2_end}", whole("E")),
    ]));
    has(&x, "<Measure><startRepeat/><voice>");
    has(&x, "<Measure><endRepeat>2</endRepeat><voice><Spanner type=\"Volta\"><Volta><endHookType>1</endHookType><beginText>1.</beginText><endings>1</endings></Volta><next><location><measures>1</measures></location></next></Spanner>");
    has(&x, "<Spanner type=\"Volta\"><Volta><beginText>2.</beginText><endings>2</endings></Volta><next><location><fractions>1/1</fractions></location></next></Spanner>");
    has(&x, "<Spanner type=\"Volta\"><prev><location><fractions>-1/1</fractions></location></prev></Spanner><BarLine><subtype>end</subtype></BarLine>");
}

#[test]
fn a_volta_repeat_counts_the_passes_that_return_through_it() {
    // `\repeat volta 3 { c'1 | \alternative { \volta 1,3 { d'1 | } \volta 2 { e'1 | } } }`
    // plays C D C E C D. MuseScore jumps back from a volta's repeat sign on all but the last
    // time it reaches it: once from each volta here, so 2 and 2 (with `times` 3 on both it
    // would play a fourth pass, C D C E C D C).
    let fwd = "<barline location=\"left\"><bar-style>heavy-light</bar-style><repeat direction=\"forward\"/></barline>";
    let start = |n: &str| {
        format!("<barline location=\"left\"><ending number=\"{n}\" type=\"start\">{n}</ending></barline>")
    };
    let end = |n: &str| {
        format!("<barline location=\"right\"><bar-style>light-heavy</bar-style><ending number=\"{n}\" type=\"stop\"/>\
                 <repeat direction=\"backward\" times=\"3\"/></barline>")
    };
    let x = mscx(&piano(&[
        &format!("{fwd}{}", whole("C")),
        &format!("{}{}{}", start("1, 3"), whole("D"), end("1, 3")),
        &format!("{}{}{}", start("2"), whole("E"), end("2")),
        &whole("F"),
    ]));
    let counts: Vec<&str> = x
        .match_indices("<endRepeat>")
        .map(|(i, _)| &x[i + 11..i + 12])
        .collect();
    assert_eq!(counts, ["2", "2"], "{x}");
    // A volta of the first passes keeps the repeat's count: `\volta 1,2` of three passes.
    let x = mscx(&piano(&[
        &format!("{fwd}{}", whole("C")),
        &format!("{}{}{}", start("1, 2"), whole("D"), end("1, 2")),
        &format!(
            "{}{}<barline location=\"right\"><ending number=\"3\" type=\"discontinue\"/></barline>",
            start("3"),
            whole("E")
        ),
    ]));
    has(&x, "<Measure><endRepeat>3</endRepeat>");
}

#[test]
fn segno_coda_and_dal_segno_are_playable_markers_and_jumps() {
    let segno = "<direction placement=\"above\"><direction-type><segno/></direction-type><sound segno=\"segno1\"/></direction>";
    let tocoda = "<direction placement=\"above\"><direction-type><coda/></direction-type><sound tocoda=\"coda1\"/></direction>";
    let ds = "<direction placement=\"above\"><direction-type><words>D.S. al Coda</words></direction-type><sound dalsegno=\"segno1\"/></direction>";
    let x = mscx(&piano(&[
        &whole("C"),
        &format!("{segno}{}", whole("D")),
        &format!("{tocoda}{}{ds}", whole("E")),
        &format!("<sound coda=\"coda1\"/>{}", whole("F")),
    ]));
    has(&x, "<Measure><Marker><style>repeat_left</style><text><sym>segno</sym></text><label>segno</label><markerType>segno</markerType></Marker>");
    // The coda sign at the start of bar 3 jumps at the end of bar 2.
    has(&x, "<Marker><style>repeat_right</style><text><sym>coda</sym></text><label>coda</label><markerType>tocoda</markerType></Marker><voice>");
    has(&x, "<Jump><style>repeat_right</style><text>D.S. al Coda</text><jumpTo>segno</jumpTo><playUntil>coda</playUntil><continueAt>codab</continueAt></Jump>");
    has(&x, "<Marker><style>repeat_left</style><text><sym>coda</sym></text><label>codab</label><markerType>codab</markerType><visible>0</visible></Marker>");
}

#[test]
fn da_capo_al_fine_plays_to_a_fine_text() {
    // `\textEndMark "Fine"` is words only, `\jump "D.C. al Fine"`
    // a dacapo sound.
    let fine = "<direction placement=\"above\"><direction-type><words>Fine</words></direction-type></direction>";
    let dc = "<direction placement=\"above\"><direction-type><words>D.C. al Fine</words></direction-type><sound dacapo=\"yes\"/></direction>";
    let x = mscx(&piano(&[
        &whole("C"),
        &format!("{}{fine}", whole("D")),
        &format!("{}{dc}", whole("E")),
    ]));
    has(&x, "<Marker><style>repeat_right</style><text>Fine</text><label>fine</label><markerType>fine</markerType></Marker><voice><Chord><durationType>whole</durationType><Note><pitch>62</pitch>");
    has(&x, "<Jump><style>repeat_right</style><text>D.C. al Fine</text><jumpTo>start</jumpTo><playUntil>fine</playUntil><continueAt></continueAt></Jump>");
    assert!(!x.contains("<StaffText>"), "{x}");

    // A plain D.C. keeps the Fine text as a text and plays to the end.
    let plain = dc.replace("D.C. al Fine", "D.C.");
    let x = mscx(&piano(&[
        &whole("C"),
        &format!("{}{fine}", whole("D")),
        &format!("{}{plain}", whole("E")),
    ]));
    has(&x, "<StaffText><text>Fine</text></StaffText>");
    has(&x, "<playUntil>end</playUntil>");
}

#[test]
fn tempo_marks_play_in_quarters_per_second() {
    let t = "<direction placement=\"above\"><direction-type><words>Andante</words></direction-type>\
        <direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>76</per-minute></metronome></direction-type><sound tempo=\"76\"/></direction>";
    let hidden = "<direction><direction-type><metronome print-object=\"no\"><beat-unit>half</beat-unit><per-minute>60</per-minute></metronome></direction-type><sound tempo=\"120\"/></direction>";
    let x = mscx(&piano(&[
        &format!("{t}{}", whole("C")),
        &format!("{hidden}{}", whole("D")),
    ]));
    has(&x, "<Tempo><tempo>1.266667</tempo><followText>1</followText><text>Andante <sym>metNoteQuarterUp</sym> = 76</text></Tempo>");
    has(&x, "<Tempo><tempo>2</tempo><followText>1</followText><visible>0</visible><text><sym>metNoteHalfUp</sym> = 60</text></Tempo>");
}

#[test]
fn words_become_staff_text_expressions_and_playing_techniques() {
    let m = format!(
        "{}{}{}{}",
        "<direction placement=\"above\"><direction-type><words>pizz.</words></direction-type></direction>",
        dir("<words font-style=\"italic\">dolce</words>", ""),
        "<direction placement=\"above\"><direction-type><words font-weight=\"bold\">Solo</words></direction-type></direction>",
        whole("C")
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<PlayTechAnnotation><playTechType>pizzicato</playTechType><text>pizz.</text></PlayTechAnnotation>");
    has(&x, "<Expression><text><i>dolce</i></text></Expression>");
    has(&x, "<StaffText><text><b>Solo</b></text></StaffText>");
}

#[test]
fn lyrics_with_verses_melismas_and_stanza_names() {
    let l = |num: u32, syl: &str, text: &str, extra: &str| {
        format!("<lyric number=\"{num}\" name=\"{num}.\"><syllabic>{syl}</syllabic><text>{text}</text>{extra}</lyric>")
    };
    let m = format!(
        "{}{}{}{}",
        with(
            &n("C", 5, 4, "quarter"),
            &(l(1, "single", "Ah", "<extend/>") + &l(2, "begin", "Hel", ""))
        ),
        with(&n("D", 5, 4, "quarter"), &l(2, "end", "lo", "")),
        n("E", 5, 4, "quarter"),
        with(&n("F", 5, 4, "quarter"), &l(1, "single", "la", ""))
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<Lyrics><ticks_f>1/2</ticks_f><text>1. Ah</text></Lyrics><Lyrics><syllabic>begin</syllabic><no>1</no><text>2. Hel</text></Lyrics>");
    has(
        &x,
        "<Lyrics><syllabic>end</syllabic><no>1</no><text>lo</text></Lyrics>",
    );
    has(&x, "<Lyrics><text>la</text></Lyrics>");
}

#[test]
fn an_empty_stanza_name_adds_no_space_and_resets_the_previous_label() {
    let lyric = |name: &str, text: &str| {
        format!("<lyric number=\"1\" name=\"{name}\"><syllabic>single</syllabic><text>{text}</text></lyric>")
    };
    for blank in ["", "   "] {
        let m = format!(
            "{}{}{}{}",
            with(&n("C", 5, 4, "quarter"), &lyric(blank, "one")),
            with(&n("D", 5, 4, "quarter"), &lyric("1.", "two")),
            with(&n("E", 5, 4, "quarter"), &lyric(blank, "three")),
            with(&n("F", 5, 4, "quarter"), &lyric("1.", "four")),
        );
        let x = mscx(&piano(&[&m]));
        for text in ["one", "1. two", "three", "1. four"] {
            has(&x, &format!("<Lyrics><text>{text}</text></Lyrics>"));
        }
        assert!(!x.contains("<text> one</text>") && !x.contains("<text> three</text>"));
    }
}

#[test]
fn an_empty_syllable_does_not_print_or_consume_a_stanza_label() {
    let lyric = |name: &str, text: &str| {
        format!("<lyric number=\"1\" name=\"{name}\"><text>{text}</text></lyric>")
    };
    let m = format!(
        "{}{}{}{}",
        with(&n("C", 5, 4, "quarter"), &lyric("2.", "")),
        with(&n("D", 5, 4, "quarter"), &lyric("2.", "one")),
        with(&n("E", 5, 4, "quarter"), &lyric("3.", " ")),
        with(&n("F", 5, 4, "quarter"), &lyric("3.", "three")),
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<Lyrics><text>2. one</text></Lyrics>");
    has(&x, "<Lyrics><text>3. three</text></Lyrics>");
    assert!(!x.contains("<text>2. </text>") && !x.contains("<text>3.  </text>"));
}

#[test]
fn lyric_elisions_keep_the_notes_hyphens_and_style_runs_stay_together() {
    let lyric = |parts: &str| format!("<lyric number=\"1\" name=\"\">{parts}</lyric>");
    let m = format!(
        "{}{}{}{}",
        with(&n("C", 5, 4, "quarter"), &lyric("<syllabic>begin</syllabic><text>pre</text>")),
        with(&n("D", 5, 4, "quarter"), &lyric("<syllabic>end</syllabic><text font-style=\"italic\">ch</text><text>e</text><elision>‿</elision><syllabic>begin</syllabic><text>a</text>")),
        with(&n("E", 5, 4, "quarter"), &lyric("<syllabic>end</syllabic><text>men</text>")),
        with(&n("F", 5, 4, "quarter"), &lyric("<text>là</text><elision/><text>bas</text><elision smufl=\"lyricsElisionNarrow\"/><text>ici</text>")),
    );
    let x = mscx(&piano(&[&m]));
    has(
        &x,
        "<Lyrics><syllabic>middle</syllabic><text>che‿a</text></Lyrics>",
    );
    has(&x, "<Lyrics><text>là‿bas‿ici</text></Lyrics>");
    assert_eq!(x.matches("<Lyrics>").count(), 4);
}

#[test]
fn lyric_text_run_spaces_and_explicit_elision_symbols_are_preserved() {
    let lyric = "<lyric number=\"1\" name=\"\"><text>two </text><text font-weight=\"bold\">words</text><elision> </elision><text>more</text></lyric>";
    let x = mscx(&piano(&[&with(&whole("C"), lyric)]));
    has(&x, "<Lyrics><text>two words more</text></Lyrics>");
}

#[test]
fn malformed_or_unknown_elisions_are_refused() {
    for parts in [
        "<elision/><text>a</text>",
        "<text>a</text><elision/>",
        "<text>a</text><elision/><text> </text>",
        "<text>a</text><elision smufl=\"unknownGlyph\"/><text>b</text>",
        "<syllabic>unknown</syllabic><text>a</text>",
    ] {
        let lyric = format!("<lyric number=\"1\">{parts}</lyric>");
        assert_eq!(refused(&piano(&[&with(&whole("C"), &lyric)])), Code::Lyric);
    }
}

#[test]
fn chord_symbols_and_figured_bass() {
    let h = "<harmony><root><root-step>G</root-step></root><kind text=\"7\">dominant</kind>\
        <degree><degree-value>9</degree-value><degree-alter>-1</degree-alter><degree-type>add</degree-type></degree></harmony>";
    let fb = "<figured-bass><figure><prefix>sharp</prefix><figure-number>6</figure-number></figure><duration>16</duration></figured-bass>";
    let x = mscx(&piano(&[&format!("{h}{fb}{}", whole("G"))]));
    has(
        &x,
        "<Harmony><harmonyInfo><name>7b9</name><root>15</root></harmonyInfo></Harmony>",
    );
    has(&x, "<FiguredBass><ticks>1/1</ticks><FiguredBassItem><brackets b0=\"0\" b1=\"0\" b2=\"0\" b3=\"0\" b4=\"0\"/><prefix>4</prefix><digit>6</digit></FiguredBassItem></FiguredBass>");
}

#[test]
fn figures_under_a_held_note_follow_their_durations() {
    // `<9>4 <8>4` under `g2`.
    let fb = |d: &str| {
        format!("<figured-bass><figure><figure-number>{d}</figure-number></figure><duration>4</duration></figured-bass>")
    };
    let m = format!(
        "{}{}{}{}{}{}",
        fb("9"),
        fb("8"),
        n("G", 3, 8, "half"),
        fb("7"),
        fb("6"),
        n("E", 3, 8, "half")
    );
    let x = mscx(&piano(&[&m]));
    let item = |d: &str| {
        format!("<FiguredBass><ticks>1/4</ticks><FiguredBassItem><brackets b0=\"0\" b1=\"0\" b2=\"0\" b3=\"0\" b4=\"0\"/><digit>{d}</digit></FiguredBassItem></FiguredBass>")
    };
    // As MuseScore writes them: the later figure moved back under the held note, no timeTick.
    has(&x, &format!("{}<Chord><durationType>half</durationType><Note><pitch>55</pitch><tpc>15</tpc></Note></Chord><location><fractions>-1/4</fractions></location>{}<location><fractions>1/4</fractions></location>{}<Chord>", item("9"), item("8"), item("7")));
    has(
        &x,
        &format!(
            "<location><fractions>-1/4</fractions></location>{}",
            item("6")
        ),
    );
}

#[test]
fn no_chord_has_no_root_and_hidden_omissions_are_named() {
    // MusicXML needs a root for N.C.; MuseScore would
    // play it.
    let nc = "<harmony><root><root-step text=\"\">C</root-step></root><kind text=\"N.C.\">none</kind></harmony>";
    // `c:13`: LilyPond's 13th chord has no 11th.
    let c13 = "<harmony><root><root-step>C</root-step></root><kind text=\"13\">dominant-13th</kind>\
        <degree print-object=\"no\"><degree-value>11</degree-value><degree-alter>0</degree-alter><degree-type>subtract</degree-type></degree></harmony>";
    // `d:sus4.7`: the hidden 7 is in the kind's text.
    let sus = "<harmony><root><root-step>D</root-step></root><kind text=\"7sus4\">suspended-fourth</kind>\
        <degree print-object=\"no\"><degree-value>7</degree-value><degree-alter>0</degree-alter><degree-type>add</degree-type></degree></harmony>";
    let x = mscx(&piano(&[
        &format!("{nc}{}", whole("D")),
        &format!("{c13}{}", whole("C")),
        &format!("{sus}{}", whole("D")),
    ]));
    has(
        &x,
        "<Harmony><harmonyInfo><name>N.C.</name></harmonyInfo></Harmony>",
    );
    has(
        &x,
        "<Harmony><harmonyInfo><name>13no11</name><root>14</root></harmonyInfo></Harmony>",
    );
    has(
        &x,
        "<Harmony><harmonyInfo><name>7sus4</name><root>16</root></harmonyInfo></Harmony>",
    );
}

#[test]
fn marks_on_chords() {
    let m = format!(
        "{}{}{}{}",
        with(&n("C", 5, 4, "quarter"), "<notations><articulations><staccato/><breath-mark/></articulations><fermata type=\"upright\"/></notations>"),
        with(&n("D", 5, 4, "quarter"), "<notations><ornaments><inverted-mordent/><tremolo type=\"single\">3</tremolo></ornaments></notations>"),
        with(&n("E", 5, 4, "quarter"), "<notations><arpeggiate/><technical><fingering>3</fingering></technical></notations>"),
        with(&n("F", 5, 4, "quarter"), "<notations><articulations><falloff/></articulations></notations>")
    );
    let x = mscx(&piano(&[&m]));
    has(&x, "<Fermata><subtype>fermataAbove</subtype></Fermata><Chord><durationType>quarter</durationType><Articulation><subtype>articStaccatoAbove</subtype></Articulation>");
    has(
        &x,
        "</Chord><Breath><symbol>breathMarkComma</symbol></Breath>",
    );
    has(&x, "<Ornament><subtype>ornamentShortTrill</subtype></Ornament><Note><pitch>74</pitch><tpc>16</tpc></Note><TremoloSingleChord><subtype>r32</subtype></TremoloSingleChord>");
    has(&x, "<Note><Fingering><text>3</text></Fingering><pitch>76</pitch><tpc>18</tpc></Note><Arpeggio><subtype>0</subtype></Arpeggio>");
    has(&x, "<ChordLine><subtype>1</subtype></ChordLine>");
}

#[test]
fn breaks_header_and_style() {
    let head = "<work><work-title>Suite</work-title></work><movement-title>Prelude</movement-title>\
        <identification><creator type=\"composer\">Lukas Bold</creator></identification>\
        <credit page=\"1\"><credit-type>title</credit-type><credit-words justify=\"center\">Suite</credit-words></credit>\
        <credit page=\"1\"><credit-type>subtitle</credit-type><credit-words justify=\"center\">in G</credit-words></credit>\
        <credit page=\"1\"><credit-type>subtitle</credit-type><credit-words justify=\"center\">for piano</credit-words></credit>\
        <credit page=\"1\"><credit-type>composer</credit-type><credit-words justify=\"right\">Lukas Bold</credit-words></credit>\
        <credit page=\"1\"><credit-type>subtitle</credit-type><credit-words justify=\"left\">I. Prelude</credit-words></credit>";
    let ms = vec![
        format!("{ATTR}{}", whole("C")),
        format!("<print new-system=\"yes\"/>{}", whole("D")),
    ];
    let xml = doc(head, PIANO, &[&ms]);
    let x = mscx(&xml);
    has(&x, "<metaTag name=\"workTitle\">Suite</metaTag><metaTag name=\"movementTitle\">Prelude</metaTag><metaTag name=\"composer\">Lukas Bold</metaTag>");
    has(&x, "<VBox><height>17.5</height><Text><style>title</style><text>Suite</text></Text><Text><style>subtitle</style><text><font size=\"12\"/>in G<br/>for piano</text></Text><Text><style>composer</style><text>Lukas Bold</text></Text><Text><style>poet</style><align>left,top</align><text><font size=\"12\"/>I. Prelude</text></Text></VBox>");
    has(
        &x,
        "<Measure><LayoutBreak><subtype>line</subtype></LayoutBreak><voice>",
    );
    let style = convert_package(&xml).unwrap().style;
    let s = flat(&style);
    has(&s, "<pageWidth>8.267717</pageWidth><pageHeight>11.692913</pageHeight><pagePrintableWidth>7.480315</pagePrintableWidth><pageEvenLeftMargin>0.393701</pageEvenLeftMargin>");
    has(&s, "<spatium>1.75</spatium><hideInstrumentNameIfOneInstrument>0</hideInstrumentNameIfOneInstrument>");
}

#[test]
fn a_lone_movement_title_stays_the_movement_title() {
    let head = "<movement-title>Nocturne</movement-title>\
        <credit page=\"1\"><credit-type>title</credit-type><credit-words justify=\"center\">Nocturne</credit-words></credit>";
    let ms = vec![format!("{ATTR}{}", whole("C"))];
    let x = mscx(&doc(head, PIANO, &[&ms]));
    has(&x, "<metaTag name=\"movementTitle\">Nocturne</metaTag>");
    assert!(!x.contains("workTitle"), "{x}");
    has(&x, "<Text><style>title</style><text>Nocturne</text></Text>");
    let work = "<work><work-title>Suite</work-title></work>";
    let x = mscx(&doc(work, PIANO, &[&ms]));
    has(&x, "<metaTag name=\"workTitle\">Suite</metaTag>");
    assert!(!x.contains("movementTitle"), "{x}");
}

#[test]
fn piano_staves_and_groups_get_braces_brackets_and_bar_lines() {
    let list = format!(
        "<part-group type=\"start\" number=\"1\"><group-symbol>bracket</group-symbol><group-barline>yes</group-barline></part-group>{}{}<part-group type=\"stop\" number=\"1\"/>",
        PIANO,
        PIANO.replace("P1", "P2")
    );
    let two = ATTR.replace("</time>", "</time><staves>2</staves>").replace(
        "<clef><sign>G</sign><line>2</line></clef>",
        "<clef number=\"1\"><sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef>",
    );
    let low = n("C", 3, 16, "whole")
        .replace("</note>", "<staff>2</staff></note>")
        .replace("<voice>1</voice>", "<voice>5</voice>");
    let p1 = vec![format!(
        "{two}{}<backup><duration>16</duration></backup>{low}",
        whole("C")
    )];
    let p2 = vec![format!("{ATTR}{}", whole("E"))];
    let x = mscx(&doc("", &list, &[&p1, &p2]));
    has(&x, "<Part id=\"1\"><Staff><StaffType group=\"pitched\"><name>stdNormal</name></StaffType><bracket type=\"1\" span=\"2\" col=\"0\"/><bracket type=\"0\" span=\"3\" col=\"1\"/><barLineSpan>1</barLineSpan></Staff><Staff><StaffType group=\"pitched\"><name>stdNormal</name></StaffType><barLineSpan>1</barLineSpan></Staff>");
    has(&x, "<clef staff=\"2\">F</clef>");
    has(&x, "<Staff id=\"3\">");
}

#[test]
fn a_voice_that_visits_the_other_staff_stays_one_voice() {
    // As the MusicXML export writes `\change Staff`: voice 1, two notes of a beam on staff 2.
    let two = ATTR.replace("</time>", "</time><staves>2</staves>").replace(
        "<clef><sign>G</sign><line>2</line></clef>",
        "<clef number=\"1\"><sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef>",
    );
    let eighth = |step, octave, staff: u8, inner: &str| {
        with(
            &n(step, octave, 2, "eighth"),
            &format!("<staff>{staff}</staff>{inner}"),
        )
    };
    let slur = |ty| format!("<notations><slur number=\"1\" type=\"{ty}\"/></notations>");
    let beam = |ty| format!("<beam number=\"1\">{ty}</beam>");
    let upper = [
        eighth("C", 5, 1, &(beam("begin") + &slur("start"))),
        eighth("G", 4, 1, &beam("continue")),
        eighth("E", 3, 2, &beam("continue")),
        eighth("C", 3, 2, &beam("end")),
        with(
            &n("C", 5, 8, "half"),
            &format!("<staff>1</staff>{}", slur("stop")),
        ),
    ]
    .concat();
    let low = n("C", 2, 16, "whole")
        .replace("</note>", "<staff>2</staff></note>")
        .replace("<voice>1</voice>", "<voice>5</voice>");
    let p1 = vec![format!(
        "{two}{upper}<backup><duration>16</duration></backup>{low}"
    )];
    let x = mscx(&doc("", PIANO, &[&p1]));
    assert_eq!(x.matches("<staffMove>1</staffMove>").count(), 2, "{x}");
    let (first, second) = x.split_once("<Staff id=\"2\"><Measure>").unwrap();
    assert_eq!(first.matches("<Chord>").count(), 5, "{x}");
    assert_eq!(second.matches("<Chord>").count(), 1, "{x}");
    assert_eq!(first.matches("<Slur/>").count(), 1, "{x}");
}

#[test]
fn drum_parts_use_the_drumset() {
    let list = "<score-part id=\"P1\"><part-name>Drums</part-name>\
        <score-instrument id=\"P1-I36\"><instrument-name>bassdrum</instrument-name></score-instrument>\
        <score-instrument id=\"P1-I43\"><instrument-name>hihat</instrument-name></score-instrument>\
        <midi-instrument id=\"P1-I36\"><midi-channel>10</midi-channel><midi-unpitched>37</midi-unpitched></midi-instrument>\
        <midi-instrument id=\"P1-I43\"><midi-channel>10</midi-channel><midi-unpitched>43</midi-unpitched></midi-instrument></score-part>";
    let d = |step: &str, oct: u8, id: &str, head: &str| {
        format!(
            "<note><unpitched><display-step>{step}</display-step><display-octave>{oct}</display-octave></unpitched>\
             <duration>8</duration><instrument id=\"{id}\"/><voice>1</voice><type>half</type><stem>up</stem>{head}</note>"
        )
    };
    let attr = ATTR.replace(
        "<clef><sign>G</sign><line>2</line></clef>",
        "<clef><sign>percussion</sign></clef>",
    );
    let ms = vec![format!(
        "{attr}{}{}",
        d("F", 4, "P1-I36", ""),
        d("G", 5, "P1-I43", "<notehead>x</notehead>")
    )];
    let x = mscx(&doc("", list, &[&ms]));
    has(
        &x,
        "<StaffType group=\"percussion\"><name>perc5Line</name><keysig>0</keysig></StaffType>",
    );
    has(&x, &format!("<Instrument id=\"drumset\"><longName>Drums</longName><trackName>bassdrum</trackName><instrumentId>drum.group.set</instrumentId><useDrumset>1</useDrumset><Drum pitch=\"36\"><head>normal</head><line>7</line><voice>0</voice><name>bassdrum</name><stem>1</stem></Drum><Drum pitch=\"42\"><head>cross</head><line>-1</line><voice>0</voice><name>hihat</name><stem>1</stem></Drum><clef>PERC</clef>{}<Channel><controller ctrl=\"0\" value=\"1\"/><controller ctrl=\"32\" value=\"0\"/><program value=\"0\"/></Channel>", playback(false)));
    has(
        &x,
        "<Note><pitch>42</pitch><tpc>20</tpc><head>cross</head></Note>",
    );
}

#[test]
fn a_drum_part_of_one_named_sound_is_that_percussion_instrument() {
    // LilyPond `\new DrumStaff \with { midiInstrument = "crash cymbals" } \drummode { cymc4 }`:
    // the exporter names the sound of the part's one drum.
    let list = "<score-part id=\"P1\"><part-name>Cymbals</part-name><part-abbreviation>Cym.</part-abbreviation>\
        <score-instrument id=\"P1-I49\"><instrument-name>crashcymbal</instrument-name>\
        <instrument-sound>metal.cymbal.crash</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I49\"><midi-channel>10</midi-channel><midi-unpitched>50</midi-unpitched></midi-instrument></score-part>";
    let attr = ATTR.replace(
        "<clef><sign>G</sign><line>2</line></clef>",
        "<clef><sign>percussion</sign></clef>",
    );
    let ms = vec![format!(
        "{attr}<note><unpitched><display-step>A</display-step><display-octave>5</display-octave></unpitched>\
         <duration>16</duration><instrument id=\"P1-I49\"/><voice>1</voice><type>whole</type><notehead>x</notehead></note>"
    )];
    let x = mscx(&doc("", list, &[&ms]));
    has(&x, &format!("<Instrument id=\"cymbal\"><longName>Cymbals</longName><shortName>Cym.</shortName><trackName>crashcymbal</trackName><instrumentId>metal.cymbal.crash</instrumentId><useDrumset>1</useDrumset><Drum pitch=\"49\"><head>cross</head><line>-2</line><voice>0</voice><name>crashcymbal</name><stem>0</stem></Drum><clef>PERC</clef>{}<Channel><controller ctrl=\"0\" value=\"1\"/><controller ctrl=\"32\" value=\"0\"/><program value=\"0\"/></Channel></Instrument>", playback(false)));

    // Score instruments without a sound, or with two sounds, are the GM kit.
    let two = list.replace(
        "</score-instrument>",
        "</score-instrument><score-instrument id=\"P1-I50\"><instrument-name>hightom</instrument-name>\
         <instrument-sound>drum.tom-tom</instrument-sound></score-instrument>",
    );
    has(&mscx(&doc("", &two, &[&ms])), "<Instrument id=\"drumset\">");
    // Without a sound (`cymc` on a DrumStaff):
    // the crash cymbal, as MuseScore's import picks it, not the GM kit.
    let none = list.replace(
        "<instrument-sound>metal.cymbal.crash</instrument-sound>",
        "",
    );
    has(
        &mscx(&doc("", &none, &[&ms])),
        "<Instrument id=\"crash-cymbal\"><longName>Cymbals</longName><shortName>Cym.</shortName><trackName>crashcymbal</trackName><instrumentId>metal.cymbal.crash</instrumentId><useDrumset>1</useDrumset><Drum pitch=\"49\">",
    );
}

#[test]
fn a_drum_part_of_bass_drums_alone_is_the_bass_drum() {
    // `\new DrumStaff \drummode { bd1 }` under "Bass Drum": the bass drum, not the kit.
    let list = "<score-part id=\"P1\"><part-name>Bass Drum</part-name><part-abbreviation>B. D.</part-abbreviation>\
        <score-instrument id=\"P1-I36\"><instrument-name>bassdrum</instrument-name></score-instrument>\
        <midi-instrument id=\"P1-I36\"><midi-channel>10</midi-channel><midi-unpitched>37</midi-unpitched></midi-instrument></score-part>";
    let attr = ATTR.replace(
        "<clef><sign>G</sign><line>2</line></clef>",
        "<clef><sign>percussion</sign></clef>",
    );
    let bd = |id: &str| {
        format!(
            "<note><unpitched><display-step>F</display-step><display-octave>4</display-octave></unpitched>\
             <duration>16</duration><instrument id=\"{id}\"/><voice>1</voice><type>whole</type></note>"
        )
    };
    let ms = vec![format!("{attr}{}", bd("P1-I36"))];
    let x = mscx(&doc("", list, &[&ms]));
    has(&x, &format!("<Instrument id=\"bass-drum\"><longName>Bass Drum</longName><shortName>B. D.</shortName><trackName>bassdrum</trackName><instrumentId>drum.bass-drum</instrumentId><useDrumset>1</useDrumset><Drum pitch=\"36\"><head>normal</head><line>7</line><voice>0</voice><name>bassdrum</name><stem>0</stem></Drum><clef>PERC</clef>{}<Channel><controller ctrl=\"0\" value=\"1\"/><controller ctrl=\"32\" value=\"0\"/><program value=\"0\"/></Channel></Instrument>", playback(false)));
    has(&x, "<Note><pitch>36</pitch>");

    // The acoustic bass drum (`bda`) beside it is still the bass drum; a snare makes the kit.
    let with = |name: &str, unpitched: u8| {
        list.replace(
            "</score-instrument>",
            &format!(
                "</score-instrument><score-instrument id=\"P1-I2\"><instrument-name>{name}</instrument-name></score-instrument>"
            ),
        )
        .replace(
            "</midi-instrument>",
            &format!(
                "</midi-instrument><midi-instrument id=\"P1-I2\"><midi-channel>10</midi-channel><midi-unpitched>{unpitched}</midi-unpitched></midi-instrument>"
            ),
        )
    };
    has(
        &mscx(&doc("", &with("acousticbassdrum", 36), &[&ms])),
        "<Instrument id=\"bass-drum\">",
    );
    has(
        &mscx(&doc("", &with("snare", 39), &[&ms])),
        "<Instrument id=\"drumset\">",
    );
}

#[test]
fn a_trumpet_at_concert_pitch_is_the_c_trumpet_with_the_source_sound_id() {
    // A trumpet (`midiInstrument = "trumpet"`, no transposition): MuseScore exports the
    // `instrumentId` as the `instrument-sound`, which `ariolos-musicxml` gives as
    // `brass.trumpet`.
    let list = "<score-part id=\"P1\"><part-name>Trumpet</part-name><part-abbreviation>Tpt.</part-abbreviation>\
        <score-instrument id=\"P1-I1\"><instrument-name>trumpet</instrument-name>\
        <instrument-sound>brass.trumpet</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>57</midi-program></midi-instrument></score-part>";
    let ms = vec![format!("{ATTR}{}", whole("C"))];
    let x = mscx(&doc("", list, &[&ms]));
    has(&x, &format!("<Instrument id=\"c-trumpet\"><longName>Trumpet</longName><shortName>Tpt.</shortName><trackName>trumpet</trackName><instrumentId>brass.trumpet</instrumentId>{}<Channel><program value=\"56\"/></Channel></Instrument>", playback(true)));
    assert!(!x.contains("brass.trumpet.c"), "{x}");
}

#[test]
fn voice_oohs_are_the_voice_with_their_own_sound_id() {
    // LilyPond `midiInstrument = "voice oohs"`.
    let list = "<score-part id=\"P1\"><part-name>Voice</part-name><score-instrument id=\"P1-I1\">\
        <instrument-name>voice oohs</instrument-name><instrument-sound>voice.oo</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>54</midi-program></midi-instrument></score-part>";
    let ms = vec![format!("{ATTR}{}", whole("C"))];
    let x = mscx(&doc("", list, &[&ms]));
    has(&x, &format!("<Instrument id=\"voice\"><longName>Voice</longName><trackName>voice oohs</trackName><instrumentId>voice.oo</instrumentId>{}<Channel><program value=\"53\"/></Channel></Instrument>", playback(true)));
}

#[test]
fn a_bass_drum_on_a_pitched_staff_keeps_its_percussion_template() {
    // LilyPond `\new Staff \with { midiInstrument = "bass drum" }`: the exporter names the
    // percussion sound, and the GM program is the piano `ariolos-midi` plays.
    let list = "<score-part id=\"P1\"><part-name>Bass Drum</part-name><part-abbreviation>B.D.</part-abbreviation>\
        <score-instrument id=\"P1-I1\"><instrument-name>bass drum</instrument-name>\
        <instrument-sound>drum.bass-drum</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I1\"><midi-channel>2</midi-channel><midi-program>1</midi-program></midi-instrument></score-part>";
    let ms = vec![format!("{ATTR}{}", n("D", 3, 16, "whole"))];
    let x = mscx(&doc("", list, &[&ms]));
    has(
        &x,
        "<StaffType group=\"pitched\"><name>stdNormal</name></StaffType>",
    );
    has(&x, &format!("<Instrument id=\"bass-drum\"><longName>Bass Drum</longName><shortName>B.D.</shortName><trackName>bass drum</trackName><instrumentId>drum.bass-drum</instrumentId>{}<Channel><program value=\"0\"/></Channel></Instrument>", playback(false)));
    assert!(!x.contains("useDrumset"), "{x}");
    has(&x, "<Note><pitch>50</pitch><tpc>16</tpc></Note>");
}

#[test]
fn measure_repeats_and_multi_measure_rests() {
    let rpt = "<attributes><measure-style><measure-repeat type=\"start\">1</measure-repeat></measure-style></attributes>";
    let stop =
        "<attributes><measure-style><measure-repeat type=\"stop\"/></measure-style></attributes>";
    let mr = "<attributes><measure-style><multiple-rest>2</multiple-rest></measure-style></attributes><note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>";
    let rest = "<note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>";
    let xml = piano(&[
        &whole("C"),
        &format!("{rpt}{}", whole("C")),
        &format!("{stop}{}", whole("D")),
        mr,
        rest,
    ]);
    let x = mscx(&xml);
    has(&x, "<Measure><measureRepeatCount>1</measureRepeatCount><voice><MeasureRepeat><subtype>1</subtype><durationType>measure</durationType><duration>1/1</duration></MeasureRepeat></voice></Measure>");
    has(
        &flat(&convert_package(&xml).unwrap().style),
        "<createMultiMeasureRests>1</createMultiMeasureRests>",
    );
}

#[test]
fn separate_multi_measure_rests_stay_separate() {
    // `R1*3 R1*2` are two rests in LilyPond; MuseScore's style
    // would join them into one rest of five bars.
    let mr = |k: u32| {
        format!("<attributes><measure-style><multiple-rest>{k}</multiple-rest></measure-style></attributes><note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>")
    };
    let rest = "<note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>";
    let x = mscx(&piano(&[&mr(3), rest, rest, &mr(2), rest, &whole("C")]));
    // A measure with notes is never part of a multi-measure rest: no break needed.
    assert_eq!(
        mm_breaks(&x),
        [true, false, false, true, false, false],
        "{x}"
    );
}

/// Per measure of the first staff: whether it breaks a multi-measure rest.
fn mm_breaks(x: &str) -> Vec<bool> {
    let first = &x[..x.find("<Staff id=\"2\">").unwrap_or(x.len())];
    first
        .split("<Measure>")
        .skip(1)
        .map(|m| m.starts_with("<breakMultiMeasureRest>1</breakMultiMeasureRest><voice>"))
        .collect()
}

#[test]
fn empty_measures_outside_lilypond_rests_stay_single_rests() {
    // `\compressEmptyMeasures R1*3 | c''1 | r1 | r1 | d''1 | R1 | R1 | e''1`: LilyPond prints
    // a three-bar rest and four single rests; MuseScore's style would join `r1 r1` and
    // `R1 R1` into two-bar rests.
    let mr3 =
        "<attributes><measure-style><multiple-rest>3</multiple-rest></measure-style></attributes>\
        <note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>";
    let rest = "<note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>";
    let r1 = "<note><rest/><duration>16</duration><voice>1</voice><type>whole</type></note>";
    let x = mscx(&piano(&[
        mr3,
        rest,
        rest,
        &whole("C"),
        r1,
        r1,
        &whole("D"),
        rest,
        rest,
        &whole("E"),
    ]));
    assert_eq!(
        mm_breaks(&x),
        [true, false, false, false, true, true, false, true, true, false],
        "{x}"
    );
    // Each of those then is a run of one empty measure, which stays a plain measure.
    let style = flat(&convert_package(&piano(&[mr3, rest, rest])).unwrap().style);
    has(
        &style,
        "<createMultiMeasureRests>1</createMultiMeasureRests><minEmptyMeasures>2</minEmptyMeasures>",
    );
}

#[test]
fn instrument_changes_carry_the_new_instrument() {
    let list = "<score-part id=\"P1\"><part-name>Flute</part-name>\
        <score-instrument id=\"P1-I1\"><instrument-name>flute</instrument-name><instrument-sound>wind.flutes.flute</instrument-sound></score-instrument>\
        <score-instrument id=\"P1-I2\"><instrument-name>Piccolo</instrument-name><instrument-sound>wind.flutes.flute.piccolo</instrument-sound></score-instrument>\
        <midi-instrument id=\"P1-I1\"><midi-channel>1</midi-channel><midi-program>74</midi-program></midi-instrument>\
        <midi-instrument id=\"P1-I2\"><midi-channel>1</midi-channel><midi-program>73</midi-program></midi-instrument></score-part>";
    let m2 = format!(
        "<attributes><transpose><diatonic>0</diatonic><chromatic>0</chromatic><octave-change>1</octave-change></transpose></attributes>\
         <sound><midi-instrument id=\"P1-I2\"><midi-program>73</midi-program></midi-instrument></sound>{}",
        whole("G")
    );
    let ms = vec![format!("{ATTR}{}", whole("C")), m2];
    let x = mscx(&doc("", list, &[&ms]));
    has(&x, &format!("<Instrument id=\"flute\"><longName>Flute</longName><trackName>flute</trackName><instrumentId>wind.flutes.flute</instrumentId>{}<Channel><program value=\"73\"/></Channel></Instrument>", playback(true)));
    has(&x, &format!("<InstrumentChange><Instrument id=\"piccolo\"><longName>Flute</longName><trackName>Piccolo</trackName><transposeDiatonic>7</transposeDiatonic><transposeChromatic>12</transposeChromatic><instrumentId>wind.flutes.flute.piccolo</instrumentId>{}<Channel><program value=\"72\"/></Channel></Instrument><visible>0</visible><text>Piccolo</text></InstrumentChange>", playback(true)));
    // Concert pitch an octave above the written G.
    has(&x, "<Note><pitch>79</pitch><tpc>15</tpc></Note>");
}

#[test]
fn constructs_the_writer_cannot_express_refuse_the_score() {
    let quarter = n("C", 5, 4, "quarter");
    let tm = |s: &str| {
        n(s, 5, 2, "eighth").replace(
            "<type>eighth</type>",
            "<type>eighth</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>",
        )
    };
    let microtone = quarter.replace("<step>C</step>", "<step>C</step><alter>0.5</alter>");
    let fill = format!("{q}{q}{q}", q = n("C", 5, 4, "quarter"));
    let fwd = "<barline location=\"left\"><bar-style>heavy-light</bar-style><repeat direction=\"forward\"/></barline>";
    let bwd = "<barline location=\"right\"><bar-style>light-heavy</bar-style><repeat direction=\"backward\"/></barline>";
    for (xml, code) in [
        (piano(&[&format!("{microtone}{fill}")]), Code::Microtone),
        (
            piano(&[&with(&whole("C"), "<notations><unknown-mark/></notations>")]),
            Code::UnknownElement,
        ),
        (
            piano(&[&format!(
                "{}{}",
                dir("<pedal type=\"sostenuto\"/>", ""),
                whole("C")
            )]),
            Code::SostenutoPedal,
        ),
        (
            piano(&[&format!(
                "{}<attributes><key><fifths>1</fifths></key></attributes>{}{}{}",
                quarter, quarter, quarter, quarter
            )]),
            Code::Key,
        ),
        (
            // Two triplet eighths and a plain quarter: the triplet never fills a base note.
            piano(&[&format!(
                "{}{}{}",
                tm("C"),
                tm("D"),
                n("E", 5, 18, "half").replace("<type>half</type>", "<type>half</type><dot/>")
            )])
            .replace("<divisions>4</divisions>", "<divisions>6</divisions>"),
            Code::TupletShape,
        ),
        (
            piano(&[&whole("C").replace("</note>", "<staff>3</staff></note>")]),
            Code::Structure,
        ),
        (
            piano(&[&format!("<backup><duration>4</duration></backup>{}", whole("C"))]),
            Code::Structure,
        ),
        (
            piano(&[&format!("{}<backup><duration>8</duration></backup>{}", whole("C"), n("D", 4, 4, "quarter"))]),
            Code::VoiceOverlap,
        ),
        (
            piano(&[&whole("C").replace("<type>whole</type>", "<type>half</type>")]),
            Code::Duration,
        ),
        (
            piano(&[&with(&whole("C"), "<notations><slur type=\"start\" number=\"1\"/></notations>")]),
            Code::SlurUnpaired,
        ),
        (
            piano(&[&with(&whole("C"), "<tie type=\"start\"/>")]),
            Code::TieUnpaired,
        ),
        (
            piano(&[&format!("{}{}", dir("<wedge type=\"crescendo\"/>", ""), whole("C"))]),
            Code::SpanUnpaired,
        ),
        (
            piano(&[&format!("<note><grace/><pitch><step>D</step><octave>5</octave></pitch><voice>1</voice><type>eighth</type></note>{}", whole("C"))])
                .replace("<grace/>", "<grace slash=\"yes\"/>")
                .replace("<type>eighth</type>", "<type>16th</type>"),
            Code::GraceType,
        ),
        (
            // The sound of `midiInstrument = "dulcimer"`, which has no template.
            piano(&[&whole("C")])
                .replace("keyboard.piano", "pitched-percussion.hammer-dulcimer")
                .replace(">acoustic grand<", ">dulcimer<")
                .replace("<midi-program>1<", "<midi-program>16<"),
            Code::InstrumentUnmapped,
        ),
        (
            piano(&[&format!(
                "<note><rest/><duration>4</duration><voice>1</voice><type>quarter</type>\
                 <notations><articulations><staccato/></articulations></notations></note>{fill}"
            )]),
            Code::RestMarks,
        ),
        (
            // A repeat inside a repeat: MuseScore plays only the last start repeat.
            piano(&[
                &format!("{fwd}{}", whole("C")),
                &format!("{fwd}{}", whole("D")),
                &format!("{}{bwd}", whole("E")),
                &format!("{}{bwd}", whole("F")),
            ]),
            Code::Repeat,
        ),
        ("<score-timewise/>".to_string(), Code::NotPartwise),
        ("<score-partwise".to_string(), Code::Unreadable),
    ] {
        assert_eq!(refused(&xml), code, "{xml}");
    }
}

#[test]
fn the_archive_round_trips() {
    let xml = piano(&[&whole("C")]);
    let bytes = convert(xml.as_bytes()).unwrap();
    let members = zip::read(&bytes).unwrap();
    let names: Vec<&str> = members.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        ["score.mscx", "score_style.mss", "META-INF/container.xml"]
    );
    let p = convert_package(&xml).unwrap();
    assert_eq!(members[0].1, p.mscx.as_bytes());
    assert_eq!(members[1].1, p.style.as_bytes());
    has(
        &flat(&String::from_utf8(members[2].1.clone()).unwrap()),
        "<rootfile full-path=\"score_style.mss\"/><rootfile full-path=\"score.mscx\"/>",
    );
    assert_eq!(convert(xml.as_bytes()).unwrap(), bytes, "deterministic");
}

/// The `next` location of the first trill line.
fn trill_next(x: &str) -> String {
    let at = x
        .find("<Spanner type=\"Trill\"><Trill>")
        .expect("a trill line");
    let next = &x[at + x[at..].find("<next>").unwrap()..];
    next[..next.find("</next>").unwrap() + 7].to_string()
}

#[test]
fn trill_lines_end_where_their_stop_note_begins() {
    // `c''2\startTrillSpan d''2 | e''1\stopTrillSpan`: LilyPond and `ariolos-midi` trill C
    // and D; the line ends at the bar line, not with E (else MuseScore trills E too).
    let ornaments = |inner: &str| format!("<notations><ornaments>{inner}</ornaments></notations>");
    let start = ornaments("<trill-mark/><wavy-line type=\"start\" number=\"1\"/>");
    let stop = ornaments("<wavy-line type=\"stop\" number=\"1\"/>");
    let x = mscx(&piano(&[
        &format!(
            "{}{}",
            with(&n("C", 5, 8, "half"), &start),
            n("D", 5, 8, "half")
        ),
        &with(&n("E", 5, 16, "whole"), &stop),
    ]));
    assert_eq!(
        trill_next(&x),
        "<next><location><measures>1</measures></location></next>"
    );
    has(&x, "<voice><Spanner type=\"Trill\"><prev><location><measures>-1</measures></location></prev></Spanner><Chord><durationType>whole</durationType><Note><pitch>76</pitch>");

    // A stop on the start note itself (a `\stopTrillSpan` on a spacer during it) ends the
    // line with that note.
    let both = ornaments(
        "<trill-mark/><wavy-line type=\"start\" number=\"1\"/><wavy-line type=\"stop\" number=\"1\"/>",
    );
    let x = mscx(&piano(&[&format!(
        "{}{}",
        with(&n("C", 5, 8, "half"), &both),
        n("D", 5, 8, "half")
    )]));
    assert_eq!(
        trill_next(&x),
        "<next><location><fractions>1/2</fractions></location></next>"
    );

    // So does a stop on an after-grace (`\afterGrace c''2\startTrillSpan { b'16\stopTrillSpan }`).
    let after = format!(
        "<note><grace steal-time-previous=\"25\"/><pitch><step>B</step><octave>4</octave></pitch>\
         <voice>1</voice><type>16th</type>{stop}</note>"
    );
    let x = mscx(&piano(&[&format!(
        "{}{after}{}",
        with(&n("C", 5, 8, "half"), &start),
        n("D", 5, 8, "half")
    )]));
    assert_eq!(
        trill_next(&x),
        "<next><location><fractions>1/2</fractions></location></next>"
    );
}

#[test]
fn a_rhythmic_staff_prints_its_notes_on_the_line() {
    // `\new RhythmicStaff { \key d \major c4 cs c d' }`: one line and a hidden clef. LilyPond
    // prints every note on the line with its stem up, no accidental and no key signature; the
    // MIDI plays the pitches.
    let attr = "<attributes><divisions>4</divisions><key><fifths>2</fifths><mode>major</mode></key>\
        <time><beats>4</beats><beat-type>4</beat-type></time><clef print-object=\"no\"><sign>G</sign><line>2</line></clef>\
        <staff-details><staff-lines>1</staff-lines></staff-details></attributes>";
    let q = |step: &str, alter: &str, octave: u8, acc: &str| {
        format!(
            "<note><pitch><step>{step}</step>{alter}<octave>{octave}</octave></pitch><duration>4</duration>\
             <voice>1</voice><type>quarter</type>{acc}</note>"
        )
    };
    let m = format!(
        "{attr}{}{}{}{}",
        q("C", "", 3, "<accidental>natural</accidental>"),
        q("C", "<alter>1</alter>", 3, "<accidental>sharp</accidental>"),
        q("C", "", 3, "<accidental>natural</accidental>"),
        q("D", "", 4, ""),
    );
    let x = mscx(&doc("", PIANO, &[&[m.clone()][..]]));
    has(
        &x,
        "<StaffType group=\"pitched\"><name>stdNormal</name><lines>1</lines><keysig>0</keysig></StaffType>",
    );
    has(&x, "<Chord><durationType>quarter</durationType><StemDirection>up</StemDirection><Note><pitch>48</pitch><tpc>14</tpc><fixed>1</fixed></Note></Chord>");
    has(
        &x,
        "<Note><pitch>49</pitch><tpc>21</tpc><fixed>1</fixed></Note>",
    );
    has(
        &x,
        "<Note><pitch>62</pitch><tpc>16</tpc><fixed>1</fixed></Note>",
    );
    assert!(!x.contains("<Accidental>"), "{x}");
    // A five-line staff, or one with its clef shown, keeps the pitches' places.
    let shown = m.replace(" print-object=\"no\"", "");
    let x = mscx(&doc("", PIANO, &[&[shown][..]]));
    assert!(!x.contains("<fixed>") && !x.contains("<keysig>"), "{x}");
}

#[test]
fn a_name_that_is_no_gm_instrument_is_the_piano_the_midi_plays() {
    // `midiInstrument = "Violin"`: the exporter names no sound and writes the piano's program,
    // as `ariolos-midi` plays it.
    let list = "<score-part id=\"P1\"><part-name>Violin</part-name><score-instrument id=\"P1-I1\">\
        <instrument-name>Violin</instrument-name></score-instrument><midi-instrument id=\"P1-I1\">\
        <midi-channel>1</midi-channel><midi-program>1</midi-program></midi-instrument></score-part>";
    let ms = vec![format!("{ATTR}{}", whole("C"))];
    let x = mscx(&doc("", list, &[&ms]));
    has(&x, &format!("<Instrument id=\"piano\"><longName>Violin</longName><trackName>Violin</trackName><instrumentId>keyboard.piano</instrumentId>{}<Channel><program value=\"0\"/></Channel></Instrument>", playback(false)));
    // A program whose sound has no template is refused, not guessed.
    let music_box = list
        .replace(">Violin</instrument-name>", ">music box</instrument-name>")
        .replace("<midi-program>1<", "<midi-program>11<");
    assert_eq!(
        refused(&doc("", &music_box, &[&ms])),
        Code::InstrumentUnmapped
    );
}

#[test]
fn a_drum_staff_of_rests_is_a_drum_part() {
    // `\new DrumStaff \drummode { R1 | r1 }`: no unpitched note, an unnamed instrument on the
    // drum channel and the percussion clef.
    let list = "<score-part id=\"P1\"><part-name></part-name><score-instrument id=\"P1-I1\">\
        <instrument-name></instrument-name></score-instrument><midi-instrument id=\"P1-I1\">\
        <midi-channel>10</midi-channel><midi-program>1</midi-program></midi-instrument></score-part>";
    let attr = ATTR.replace(
        "<clef><sign>G</sign><line>2</line></clef>",
        "<clef><sign>percussion</sign></clef>",
    );
    let ms = vec![
        format!(
            "{attr}<note><rest measure=\"yes\"/><duration>16</duration><voice>1</voice></note>"
        ),
        "<note><rest/><duration>16</duration><voice>1</voice><type>whole</type></note>".to_string(),
    ];
    let x = mscx(&doc("", list, &[&ms]));
    has(
        &x,
        "<StaffType group=\"percussion\"><name>perc5Line</name><keysig>0</keysig></StaffType>",
    );
    has(&x, "<Instrument id=\"drumset\"><trackName></trackName><instrumentId>drum.group.set</instrumentId><useDrumset>1</useDrumset><clef>PERC</clef>");
}

#[test]
fn long_tie_chains_pair_in_linear_time() {
    // 32,000 tied quarters of one pitch (7 MB): looking at every stop for every start would
    // take minutes.
    let tied = |stop: bool, start: bool| {
        let (mut ties, mut notations) = (String::new(), String::new());
        if stop {
            ties.push_str("<tie type=\"stop\"/>");
            notations.push_str("<tied type=\"stop\"/>");
        }
        if start {
            ties.push_str("<tie type=\"start\"/>");
            notations.push_str("<tied type=\"start\"/>");
        }
        format!(
            "<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration>{ties}\
             <voice>1</voice><type>quarter</type><notations>{notations}</notations></note>"
        )
    };
    let bars = 8_000;
    let measures: Vec<String> = (0..bars)
        .map(|m| {
            (0..4)
                .map(|k| tied(m + k > 0, m + 1 < bars || k < 3))
                .collect::<String>()
        })
        .collect();
    let refs: Vec<&str> = measures.iter().map(String::as_str).collect();
    let xml = piano(&refs);
    let t = std::time::Instant::now();
    let p = convert_package(&xml).unwrap_or_else(|e| panic!("refused: {e}"));
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    assert_eq!(p.mscx.matches("<Tie/>").count(), 4 * bars - 1);
}
