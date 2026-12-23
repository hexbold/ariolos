//! Lyrics as `\lyricsto` aligns them: stanza labels, `ignoreMelismata`, skips and unfolded
//! repeats inside lyric mode, manual beams with and without automatic beaming,
//! `melismaBusyProperties`, `\melisma`, quoted syllables, NullVoice aligners, lyrics above the
//! staff, `\dynamicUp`, switching `associatedVoice` and `includeGraceNotes`, `\markup`
//! syllables, lyric fonts and vocal names.

use ariolos_musicxml::{export_source, interpret_source};

fn xml(body: &str) -> String {
    let source = format!("\\version \"2.24.0\"\n\\language \"english\"\n{body}\n");
    let out = export_source(&source).unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["musicxml"].as_str().unwrap().to_string()
}

/// A melody in voice "mel" with lyric lines following it.
fn song(melody: &str, lines: &[&str]) -> String {
    let lyrics: String = lines
        .iter()
        .map(|l| format!("\\new Lyrics \\lyricsto \"mel\" \\lyricmode {{ {l} }}\n"))
        .collect();
    xml(&format!(
        "\\score {{ << \\new Staff {{ \\new Voice = \"mel\" {{ {melody} }} }}\n{lyrics} >> \\layout {{}} }}"
    ))
}

/// Each `<note>` element in document order.
fn notes(xml: &str) -> Vec<&str> {
    xml.match_indices("<note")
        .filter(|(i, _)| xml[*i + 5..].starts_with(['>', ' ']))
        .map(|(i, _)| &xml[i..i + xml[i..].find("</note>").unwrap()])
        .collect()
}

/// The `<text>` of lyric `number` on each note (empty where it has none).
fn verse(xml: &str, number: u32) -> Vec<String> {
    let open = format!("<lyric number=\"{number}\"");
    notes(xml)
        .iter()
        .map(|n| match n.find(&open) {
            Some(i) => {
                let l = &n[i..];
                let s = l.find("<text>").unwrap() + 6;
                l[s..s + l[s..].find("</text>").unwrap()].to_string()
            }
            None => String::new(),
        })
        .collect()
}

fn syllabic(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<syllabic>") {
        let after = &rest[i + 10..];
        let j = after.find("</syllabic>").unwrap();
        out.push(after[..j].to_string());
        rest = &after[j..];
    }
    out
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn stanza_label_names_the_verse_and_is_no_syllable() {
    let x = song(
        "c'4 d'4 e'4 f'4",
        &[
            "\\set stanza = \"1.\" one two three four",
            "\\set Lyrics.stanza = \\markup { \\bold \"2.\" } un deux trois quatre",
        ],
    );
    assert_eq!(verse(&x, 1), strs(&["one", "two", "three", "four"]));
    assert_eq!(verse(&x, 2), strs(&["un", "deux", "trois", "quatre"]));
    assert_eq!(x.matches("<lyric number=\"1\" name=\"1.\">").count(), 4);
    assert_eq!(x.matches("<lyric number=\"2\" name=\"2.\">").count(), 4);
    assert!(!x.contains("stanza"));
}

#[test]
fn ignore_melismata_gives_slurred_notes_a_syllable_until_unset() {
    let x = song(
        "d'4 a'8( b'8) c''8( d''8) e''4",
        &[
            "Sing all we joy",
            "Ring \\set ignoreMelismata = ##t mer -- ry \\unset ignoreMelismata bells now",
        ],
    );
    assert_eq!(verse(&x, 1), strs(&["Sing", "all", "", "we", "", "joy"]));
    // After \unset the slur C5-D5 is a melisma again: bells on C5, now on E5.
    assert_eq!(
        verse(&x, 2),
        strs(&["Ring", "mer", "ry", "bells", "", "now"])
    );
    assert!(!x.contains("ignoreMelismata"));
}

#[test]
fn skips_and_unfolded_repeats_in_lyric_mode_take_one_note_each() {
    let x = song(
        "c'4 d'4 e'4 f'4 g'4 a'4 b'4 c''4",
        &[
            "one \\repeat unfold 3 { \\skip 1 } five \\skip 2. \\skip 4 eight",
            "a \\repeat unfold 2 _ b \\repeat volta 2 { c d } e f g",
        ],
    );
    assert_eq!(
        verse(&x, 1),
        strs(&["one", "", "", "", "five", "", "", "eight"])
    );
    assert_eq!(verse(&x, 2), strs(&["a", "", "", "b", "c", "d", "e", "f"]));
    assert!(!x.contains("<text>1</text>") && !x.contains("unfold") && !x.contains("skip"));
}

#[test]
fn a_skip_keeps_a_hyphenated_word_running() {
    let x = song("c'4 d'4 e'4 f'4", &["my dar -- _ ling"]);
    assert_eq!(verse(&x, 1), strs(&["my", "dar", "", "ling"]));
    assert_eq!(syllabic(&x), strs(&["single", "begin", "end"]));
}

#[test]
fn manual_beams_are_melismata_only_without_automatic_beaming() {
    let x = song(
        "g'4 a'8[ b'8] c''2 | \\autoBeamOff a'4 g'8[ fs'8] g'2",
        &["Come and see the a -- bove __ us."],
    );
    assert_eq!(
        verse(&x, 1),
        strs(&["Come", "and", "see", "the", "a", "bove", "", "us."])
    );
    assert!(notes(&x)[5].contains("<extend/>"));
}

#[test]
fn quoted_syllables_lose_quotes_and_escapes() {
    let x = song("c'4 d'4 e'4", &["\"e in\" \"\\\"word,\\\"\" so~it"]);
    assert_eq!(verse(&x, 1), strs(&["e in", "\"word,\"", "so"]));
    let last = notes(&x)[2];
    assert!(last.contains("<elision>\u{203f}</elision>"));
    assert!(last.contains("<text>it</text>"));
}

#[test]
fn elisions_keep_the_note_hyphens_and_extender_of_the_whole_syllable() {
    let x = song(
        "c'4 d'4 e'8( f'8) g'4",
        &["pre -- che~a -- \"pa~ce~a\" __ end"],
    );
    let ns = notes(&x);
    assert_eq!(ns.len(), 5);
    assert_eq!(ns[1].matches("<lyric ").count(), 1);
    assert_eq!(ns[1].matches("<elision>\u{203f}</elision>").count(), 1);
    assert_eq!(syllabic(ns[1]), strs(&["end", "begin"]));
    assert!(ns[1].contains("<text>che</text>") && ns[1].contains("<text>a</text>"));
    assert_eq!(ns[2].matches("<elision>\u{203f}</elision>").count(), 2);
    assert_eq!(syllabic(ns[2]), strs(&["end", "single", "single"]));
    assert!(ns[2].contains("<extend/>"));
    assert!(!ns[3].contains("<lyric"));
    assert_eq!(verse(&x, 1), strs(&["pre", "che", "pa", "", "end"]));
}

#[test]
fn a_stanza_change_after_a_skip_labels_the_next_word_without_moving_it() {
    let x = song(
        "c'4 d'4 e'4 f'4",
        &["\\set Lyrics.stanza = \"10.\" _ first \\set stanza = \"Chorus\" second third"],
    );
    let ns = notes(&x);
    assert_eq!(verse(&x, 1), strs(&["", "first", "second", "third"]));
    assert!(ns[1].contains("name=\"10.\""));
    assert!(ns[2].contains("name=\"Chorus\""));
    assert!(ns[3].contains("name=\"Chorus\""));
}

#[test]
fn an_empty_stanza_label_is_an_explicit_reset_in_musicxml() {
    let x = song(
        "c'4 d'4 e'4 f'4",
        &["\\set stanza = \"1.\" one \\set stanza = \"\" two three four"],
    );
    let ns = notes(&x);
    assert!(ns[0].contains("name=\"1.\""));
    assert!(ns[1..].iter().all(|n| n.contains("name=\"\"")));
    assert_eq!(verse(&x, 1), strs(&["one", "two", "three", "four"]));
}

#[test]
fn underscore_in_an_unquoted_word_is_a_space() {
    let x = song("c'4 d'4 e'4", &["Che_in ta_e_in \"a_b\""]);
    assert_eq!(verse(&x, 1), strs(&["Che in", "ta e in", "a_b"]));
    let x = xml("\\score { { c'4 d'4 } \\addlyrics { Che_in la } \\layout {} }");
    assert_eq!(verse(&x, 1), strs(&["Che in", "la"]));
}

#[test]
fn settings_and_skips_in_a_braced_lyricsto_block() {
    // `\lyricsto "mel" { .. }` without `\lyricmode`: the parser reads it outside lyric mode.
    let x = xml(concat!(
        "\\score { << \\new Staff { \\new Voice = \"mel\" { c'4( d'4) e'4 f'4 g'4 a'4 } }\n",
        "\\new Lyrics \\lyricsto \"mel\" { \\set stanza = \"1.\" \\set ignoreMelismata = ##t ",
        "Ky -- ri \\unset ignoreMelismata e \\skip 4 \\unset stanza la la } >> \\layout {} }"
    ));
    assert_eq!(verse(&x, 1), strs(&["Ky", "ri", "e", "", "la", "la"]));
    assert_eq!(x.matches("<lyric number=\"1\" name=\"1.\">").count(), 3);
}

#[test]
fn nullvoice_lyrics_go_to_the_printed_notes_and_the_aligner_is_not_written() {
    let x = xml("\\score { << \\new Staff = \"w\" << \
         \\new Voice = \"s\" { \\voiceOne c''4 c''4 d''8( c''8) bf'4 } \
         \\new Voice = \"a\" { \\voiceTwo a'4 a'4 bf'4 g'8( f'8) } \
         \\new NullVoice = \"al\" { c''4 c''4 d''8( c''8) bf'8( a'8) } >> \
         \\new Lyrics \\lyricsto \"al\" { Lord, have mer -- cy, } >> \\layout {} }");
    let ns = notes(&x);
    assert_eq!(ns.len(), 10, "the NullVoice adds no notes");
    assert!(ns
        .iter()
        .all(|n| n.contains("<voice>1</voice>") || n.contains("<voice>2</voice>")));
    let with: Vec<&str> = ns
        .iter()
        .copied()
        .filter(|n| n.contains("<lyric"))
        .collect();
    assert_eq!(with.len(), 4);
    // Each syllable sits on the upper voice's note at the aligner's onset.
    for (n, step) in with.iter().zip(["C", "C", "D", "B"]) {
        assert!(n.contains("<voice>1</voice>"), "{n}");
        assert!(n.contains(&format!("<step>{step}</step>")), "{n}");
    }
}

#[test]
fn lyrics_aligned_above_a_staff_are_placed_above() {
    let x = xml("\\score { << \\new Staff = \"w\" << \
         \\new Voice = \"s\" { \\voiceOne e''4 c''4 } \\new Voice = \"a\" { \\voiceTwo c''2 } >> \
         \\new Lyrics \\with { alignAboveContext = \"w\" } \\lyricsto \"s\" { up per } \
         \\new Lyrics \\lyricsto \"a\" { low } >> \\layout {} }");
    assert_eq!(
        x.matches("<lyric number=\"1\" name=\"\" placement=\"above\">")
            .count(),
        2
    );
    assert_eq!(x.matches("<lyric number=\"1\" name=\"\">").count(), 1);
}

#[test]
fn split_voice_first_branch_gets_no_words_of_the_named_voice() {
    let x = song(
        "c''2 c''2 | << { e''2 d''2 } \\\\ { c''2 b'2 } >> | c''2 c''2",
        &["one two A -- men."],
    );
    let v = verse(&x, 1);
    assert_eq!(v.iter().filter(|s| !s.is_empty()).count(), 4);
    assert_eq!(v[v.len() - 2..], strs(&["A", "men."]));
}

#[test]
fn dynamic_up_places_dynamics_and_hairpins_above_unless_directed() {
    let x = song(
        "\\dynamicUp c''4\\p d''4\\< e''4 f''4\\! | c''4^\\f d''4_\\p \\dynamicNeutral e''4\\mf f''4",
        &[],
    );
    // The dynamics' and hairpins' directions (not the starting tempo's).
    let placements: Vec<&str> = x
        .match_indices("<direction placement=\"")
        .filter(|(i, _)| !x[*i..*i + x[*i..].find("</direction>").unwrap()].contains("<metronome"))
        .map(|(i, _)| {
            let s = &x[i + 22..];
            &s[..s.find('"').unwrap()]
        })
        .collect();
    assert_eq!(placements, ["above", "above", "above", "below", "below"]);
    assert!(x.contains("<wedge type=\"crescendo\""));
}

#[test]
fn melisma_busy_properties_choose_which_spanners_hold_a_melisma() {
    // Checked against LilyPond 2.26: an empty list gives every note a syllable.
    let x = song(
        "\\time 3/4 \\set melismaBusyProperties = #'() c'4 d'4( e'4) | g'8[ f'8] f'4~ f'4",
        &["Ky -- ri -- e e -- le -- i -- son"],
    );
    assert_eq!(
        verse(&x, 1),
        strs(&["Ky", "ri", "e", "e", "le", "i", "son"])
    );
    // Only ties: the slur and the manual beam (automatic beaming off) hold none; `\unset`
    // brings the slur back.
    let x = song(
        "\\autoBeamOff \\set Staff.melismaBusyProperties = #'(tieMelismaBusy) \
         c'4( d'4) e'4~ e'4 | f'8[ g'8] a'4 \\unset Staff.melismaBusyProperties b'4( c''4) | d''1",
        &["a b c d e f g h"],
    );
    assert_eq!(
        verse(&x, 1),
        strs(&["a", "b", "c", "", "d", "e", "f", "g", "", "h"])
    );
}

#[test]
fn a_new_lyrics_context_named_again_by_context_follows_its_voice() {
    // `\new Lyrics = "l1" \context Lyrics = "l1" \lyricsto ..`: the slur still holds a melisma.
    let x = xml(
        "\\score { << \\new Voice = \"v\" { \\time 2/4 c'4 d'4 | e'4( f'4) | g'2 } \
         \\new Lyrics = \"l1\" \
         \\context Lyrics = \"l1\" \\lyricsto \"v\" { One two three four } >> \\layout {} }",
    );
    assert_eq!(verse(&x, 1), strs(&["One", "two", "three", "", "four"]));
}

#[test]
fn choir_template_lyric_line_declared_before_its_staff() {
    // An empty `\new Lyrics = "s"` before a staff keeps the staff and prints above it.
    let x = xml("\\score { \\new ChoirStaff << \
         \\new Lyrics = \"sopranos\" \
         \\new Staff = \"women\" << \
           \\new Voice = \"sop\" { \\voiceOne \\time 2/4 e''4( d''4) | c''2 } \
           \\new Voice = \"alt\" { \\voiceTwo c''4 b'4 | a'2 } >> \
         \\new Lyrics = \"altos\" \
         \\context Lyrics = \"sopranos\" \\lyricsto \"sop\" { Sop -- ra } \
         \\context Lyrics = \"altos\" \\lyricsto \"alt\" { Al -- to -- so } >> \\layout {} }");
    assert_eq!(verse(&x, 1), strs(&["Sop", "", "Al", "to", "ra", "so"]));
    assert_eq!(
        x.matches("<lyric number=\"1\" name=\"\" placement=\"above\">")
            .count(),
        2
    );
    assert_eq!(x.matches("<lyric number=\"1\" name=\"\">").count(), 3);
}

#[test]
fn repeat_alternatives_in_lyrics_follow_the_music() {
    // Checked against LilyPond 2.26: a volta repeat sings its body once, then each
    // alternative; `\repeat unfold` gives the first alternative to the earliest passes.
    let melody =
        "\\time 2/4 \\repeat volta 2 { c'4 d'4 } \\alternative { { e'4 f'4 } { g'4 a'4 } } b'2";
    for words in [
        "\\new Lyrics \\lyricsto \"v\" { \\repeat volta 2 { la li } \\alternative { { one two } { three four } } end }",
        "\\new Lyrics \\lyricsto \"v\" \\lyricmode { \\repeat volta 2 { la li } \\alternative { { one two } { three four } } end }",
    ] {
        let x = xml(&format!(
            "\\score {{ << \\new Voice = \"v\" {{ {melody} }} {words} >> \\layout {{}} }}"
        ));
        assert_eq!(
            verse(&x, 1),
            strs(&["la", "li", "one", "two", "three", "four", "end"])
        );
    }
    let x = xml("\\score { << \\new Voice = \"v\" { \\time 3/4 \
         \\repeat unfold 3 { c'4 } \\alternative { { d'4 } { e'4 } } } \
         \\new Lyrics \\lyricsto \"v\" \\lyricmode { \\repeat unfold 3 { x } \\alternative { { y } { z } } } \
         >> \\layout {} }");
    assert_eq!(verse(&x, 1), strs(&["x", "y", "x", "y", "x", "z"]));
}

#[test]
fn ignore_melismata_set_in_the_lyrics_decides_from_the_note_after_its_syllable() {
    // Checked against LilyPond 2.26 (its MIDI lyric events): the lyrics read a `\set` together
    // with the syllable after it, so the slurred note after that syllable is still decided
    // with the old value. Every second note here ends a two-note slur.
    let x = song(
        "c'4( d'4) e'4( f'4) | g'4( a'4) b'4( c''4) | c''4( d''4) e''4( f''4) | g''1",
        &[
            "ba bb \\set ignoreMelismata = ##t bc bd be \\set ignoreMelismata = ##f bf bg bh bi",
            "da \\set ignoreMelismata = ##t db dc dd de \\unset ignoreMelismata df dg dh di",
        ],
    );
    assert_eq!(
        verse(&x, 1),
        strs(&["ba", "", "bb", "", "bc", "bd", "be", "bf", "bg", "", "bh", "", "bi"])
    );
    assert_eq!(
        verse(&x, 2),
        strs(&["da", "", "db", "dc", "dd", "de", "df", "", "dg", "", "dh", "", "di"])
    );
}

#[test]
fn lyrics_with_block_sets_stanza_and_ignore_melismata_from_the_start() {
    let x = xml(
        "\\score { << \\new Staff \\new Voice = \"mel\" { c'4( d'4) e'4( f'4) } \
         \\new Lyrics \\with { stanza = \"1.\" ignoreMelismata = ##t } \\lyricsto \"mel\" { one two three four } \
         \\new Lyrics \\with { stanza = \\markup { \\bold \"2.\" } } \\lyricsto \"mel\" { un deux } \
         >> \\layout {} }",
    );
    assert_eq!(verse(&x, 1), strs(&["one", "two", "three", "four"]));
    assert_eq!(verse(&x, 2), strs(&["un", "", "deux", ""]));
    assert_eq!(x.matches("<lyric number=\"1\" name=\"1.\">").count(), 4);
    assert_eq!(x.matches("<lyric number=\"2\" name=\"2.\">").count(), 2);
}

#[test]
fn a_tie_into_a_rest_or_spacer_holds_no_melisma_but_one_across_a_grace_does() {
    // Checked against LilyPond 2.26: a tie event makes the next note of the voice a melisma
    // even when the tie finds no matching head; a rest or spacer in between ends it, a grace
    // note does not.
    let x = song(
        "b'4~ s4 c''2 | d''4~ r4 d''2 | e''4~ \\grace f''8 e''4 g''4~ << { g''4 } >> | c'4~ d'4 e'2",
        &["sa sb sc sd se sf sg sh si"],
    );
    // One entry per <note>: the spacer is an unprinted rest, the grace note a note.
    assert_eq!(
        verse(&x, 1),
        strs(&["sa", "", "sb", "sc", "", "sd", "se", "", "", "sf", "", "sg", "", "sh"])
    );
}

#[test]
fn nullvoice_lines_and_a_printed_voice_line_on_one_staff_get_distinct_numbers() {
    // The aligner's syllables land on the soprano notes, which carry a line of their own:
    // the staff's lines are numbered in their order, 1 and 2 for the aligner, 3 for "s".
    let x = xml("\\score { << \\new Staff << \
         \\new Voice = \"s\" { \\voiceOne e''4 d''4 c''4 b'4 } \
         \\new Voice = \"a\" { \\voiceTwo c''4 b'4 a'4 g'4 } \
         \\new NullVoice = \"al\" { c''4 b'4 a'4 g'4 } >> \
         \\new Lyrics \\lyricsto \"al\" { one two three four } \
         \\new Lyrics \\lyricsto \"al\" { un deux trois quatre } \
         \\new Lyrics \\lyricsto \"s\" { sop ra no line } \
         >> \\layout {} }");
    // Soprano notes first, then the alto notes without words.
    let empty = ["", "", "", ""];
    for (n, words) in [
        (1, ["one", "two", "three", "four"]),
        (2, ["un", "deux", "trois", "quatre"]),
        (3, ["sop", "ra", "no", "line"]),
    ] {
        assert_eq!(verse(&x, n), strs(&[&words[..], &empty[..]].concat()));
    }
    for n in 1..=3 {
        assert_eq!(x.matches(&format!("<lyric number=\"{n}\"")).count(), 4);
    }
}

#[test]
fn melisma_commands_hold_the_notes_from_their_moment_until_melisma_end() {
    // Checked against LilyPond 2.26: `\melisma` before a note holds that note,
    // `\melismaEnd` before a note frees it; `\set melismaBusy` works the same way.
    let x = song(
        "c'4 \\melisma d'8 e'8 f'4 \\melismaEnd g'4 | \\set melismaBusy = ##t a'4 b'4 \
         \\unset melismaBusy c''2 | d''1",
        &["one two three four five six"],
    );
    assert_eq!(
        verse(&x, 1),
        strs(&["one", "", "", "", "two", "", "", "three", "four"])
    );
    // Without `melismaBusy` in `melismaBusyProperties` the commands hold nothing.
    let x = song(
        "\\set melismaBusyProperties = #'(slurMelismaBusy tieMelismaBusy) \
         c'4 \\melisma d'4( e'4) \\melismaEnd f'4",
        &["one two three four"],
    );
    assert_eq!(verse(&x, 1), strs(&["one", "two", "", "three"]));
}

/// Soprano and alto on one staff, with one lyric line.
fn duet(sop: &str, alt: &str, lyrics: &str) -> String {
    xml(&format!(
        "\\score {{ << \\new Staff << \
         \\new Voice = \"sop\" {{ \\voiceOne {sop} }} \
         \\new Voice = \"alt\" {{ \\voiceTwo {alt} }} >> \
         {lyrics} >> \\layout {{}} }}"
    ))
}

#[test]
fn associated_voice_set_in_the_lyrics_moves_the_line_after_its_syllable() {
    // Checked against LilyPond 2.26: the syllable read with the setting still goes to the
    // old voice; the next one to the new voice's first free note that starts later, whose
    // own slurs hold their melismata.
    let x = duet(
        "c''4( d''4) e''4 f''4 | g''2 a''4 b''4 | c'''1",
        "a'8 a'8 b'8 b'8 c''4 c''8 c''8 | e''8( e''8) f''8 f''8 g''2 | g''1",
        "\\new Lyrics \\lyricsto \"sop\" { one \\set associatedVoice = \"alt\" two three four \
         five \\set associatedVoice = \"sop\" six seven eight nine ten }",
    );
    // Bar by bar, soprano notes first, then alto.
    let bars: [&[&str]; 6] = [
        &["one", "", "two", ""],
        &["", "", "", "", "", "three", "four"],
        &["", "seven", "eight"],
        &["five", "", "six", "", ""],
        &["nine"],
        &[""],
    ];
    assert_eq!(verse(&x, 1), strs(&bars.concat()));
    assert_eq!(x.matches("<lyric ").count(), 9);
}

#[test]
fn associated_voice_of_the_lyrics_context_wins_over_lyricsto() {
    // Checked against LilyPond 2.26: the line follows "sop" from its first syllable.
    let x = duet(
        "r8 c''8 d''4 e''4 f''4 | g''1",
        "a'4 b'4 c''4 d''8 d''8 | e''8 e''8 f''8 f''8 g''2",
        "\\new Lyrics \\with { associatedVoice = \"sop\" } \\lyricsto \"alt\" \
         { one two three four five six seven }",
    );
    // Bar by bar, soprano notes (a rest first) and then alto.
    let bars: [&[&str]; 4] = [
        &["", "one", "two", "three", "four"],
        &["", "", "", "", ""],
        &["five"],
        &["", "", "", "", ""],
    ];
    assert_eq!(verse(&x, 1), strs(&bars.concat()));
}

#[test]
fn include_grace_notes_gives_grace_notes_syllables() {
    // Checked against LilyPond 2.26. From `\with` it holds from the start; set in the lyrics
    // it is read with the syllable after it, so it decides from the following note on.
    let melody =
        "\\grace d'8 c'4 \\grace f'8 e'4 \\grace a'8 g'4 \\grace c''8 b'4 | \\grace d''8 c''1";
    let x = xml(&format!(
        "\\score {{ << \\new Staff \\new Voice = \"mel\" {{ {melody} }} \
         \\new Lyrics \\with {{ includeGraceNotes = ##t }} \\lyricsto \"mel\" \
         {{ a b c d e f g h i j }} \
         \\new Lyrics \\lyricsto \"mel\" {{ one two \\set includeGraceNotes = ##t three four \
         five six \\set includeGraceNotes = ##f seven eight }} >> \\layout {{}} }}"
    ));
    assert_eq!(
        verse(&x, 1),
        strs(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"])
    );
    assert_eq!(
        verse(&x, 2),
        strs(&["", "one", "", "two", "", "three", "four", "five", "six", "seven"])
    );
}

#[test]
fn with_grace_notes_the_grace_slur_and_ties_across_graces_hold_melismata() {
    // Checked against LilyPond 2.26: the acciaccatura's slur holds its main note, a plain
    // `\grace` does not; a grace note between tied notes is held and keeps the tie.
    let line = |melody: &str| {
        xml(&format!(
            "\\score {{ << \\new Staff \\new Voice = \"mel\" {{ {melody} }} \
             \\new Lyrics \\with {{ includeGraceNotes = ##t }} \\lyricsto \"mel\" \
             {{ one two three four five six }} >> \\layout {{}} }}"
        ))
    };
    let x = line("c'4 \\grace d'8 e'4 \\acciaccatura f'8 g'4 a'4 | b'1");
    assert_eq!(
        verse(&x, 1),
        strs(&["one", "two", "three", "four", "", "five", "six"])
    );
    let x = line("c'4~ \\grace d'8 c'4 e'4~ \\acciaccatura f'8 e'4 | g'1");
    assert_eq!(verse(&x, 1), strs(&["one", "", "", "two", "", "", "three"]));
}

#[test]
fn adjacent_implicit_grace_slurs_balance_the_shared_stop_and_start() {
    // LilyPond 2.26 holds both e' and c', then resumes syllables at the main d'.
    // The shared stop/start at e' must not leave an extra open lyric melisma.
    let x = xml(
        "\\score { << \\new Staff \\new Voice = \"mel\" { \\time 4/4 \
         \\acciaccatura { d'8 } \\acciaccatura { e'8 } c'4 d'4 e'4 f'4 } \
         \\new Lyrics \\with { includeGraceNotes = ##t } \\lyricsto \"mel\" \
         { one two three four five six } >> \\layout {} }",
    );
    assert_eq!(verse(&x, 1), strs(&["one", "", "", "two", "three", "four"]));
}

/// The `<text>` elements of each lyric of `number` in document order, with their attributes:
/// `<text font-style="italic">two</text>` reads `[font-style="italic"]two`, runs join with `+`.
fn styled(xml: &str, number: u32) -> Vec<String> {
    let open = format!("<lyric number=\"{number}\"");
    let mut out = Vec::new();
    for n in notes(xml) {
        let Some(i) = n.find(&open) else { continue };
        let l = &n[i..i + n[i..].find("</lyric>").unwrap()];
        let mut texts = Vec::new();
        let mut rest = l;
        while let Some(k) = rest.find("<text") {
            let tag_end = k + rest[k..].find('>').unwrap();
            let attrs = rest[k + 5..tag_end].trim();
            let close = tag_end + rest[tag_end..].find("</text>").unwrap();
            let body = &rest[tag_end + 1..close];
            texts.push(if attrs.is_empty() {
                body.to_string()
            } else {
                format!("[{attrs}]{body}")
            });
            rest = &rest[close..];
        }
        out.push(texts.join("+"));
    }
    out
}

#[test]
fn markup_syllables_take_their_notes_and_their_font() {
    // Checked against LilyPond 2.26 (MIDI lyric events and SVG fonts): a `\markup` is one
    // syllable, `\concat` joins without a space, and differently styled words are separate
    // `<text>` runs of one syllable.
    let x = xml(
        "\\score { \\new Staff { c''4 d'' e'' f'' | g''4 a'' b'' c''' | d'''1 } \
         \\addlyrics { la \\markup { \\italic lo } \\markup \\bold \"li\" \\markup \\italic glo -- ry \
           \\markup \\concat { se ven } \\markup { \\bold Lo \\italic rem } end } \\layout {} }",
    );
    assert_eq!(
        styled(&x, 1),
        strs(&[
            "la",
            "[font-style=\"italic\"]lo",
            "[font-weight=\"bold\"]li",
            "[font-style=\"italic\"]glo",
            "ry",
            "seven",
            "[font-weight=\"bold\"]Lo+[font-style=\"italic\"] rem",
            "end",
        ])
    );
    assert_eq!(
        syllabic(&x),
        strs(&["single", "single", "single", "begin", "end", "single", "single", "single"])
    );
    // The same words in a `\lyricsto` block that the parser reads outside lyric mode.
    let y = xml(
        "\\score { << \\new Voice = \"v\" { c''4 d'' e'' f'' | g''1 } \
         \\new Lyrics \\lyricsto \"v\" { la \\markup { \\italic lo } \\markup \\bold \"li\" lu -- le } \
         >> \\layout {} }",
    );
    assert_eq!(
        styled(&y, 1),
        strs(&[
            "la",
            "[font-style=\"italic\"]lo",
            "[font-weight=\"bold\"]li",
            "lu",
            "le"
        ])
    );
}

#[test]
fn lyric_text_font_overrides_set_italic_and_bold() {
    // Checked against LilyPond 2.26 (SVG fonts): `\with` holds from the start, `\once` for one
    // syllable, `\revert` and `\undo` restore the upright and medium default (also over a
    // `\with` override), other shapes are upright, and a markup's `\upright` or `\bold`
    // changes the line's font for its words.
    let x = xml(
        "\\score { << \\new Voice = \"v\" { c''4 d'' e'' f'' | g''4 a'' b'' c''' | d'''1 } \
         \\new Lyrics \\with { \\override LyricText.font-series = #'bold } \\lyricsto \"v\" { \
           \\override LyricText.font-shape = #'italic la \
           \\once \\override LyricText.font-shape = #'upright le \
           \\revert LyricText.font-shape li \
           \\override Lyrics.LyricText.font-shape = #'italic lo \
           \\undo \\override LyricText.font-series = #'bold lu \
           \\override LyricText.font-shape = #'caps ma \
           \\once \\override LyricText.font-series = #'bold me mi mo } \
         \\new Lyrics \\with { \\override LyricText.font-shape = #'italic } \\lyricsto \"v\" \
           { aa \\revert LyricText.font-shape bb \
             \\override LyricText.font-shape = #'italic \\markup \\bold cc \\markup \\upright dd ee } \
         >> \\layout {} }",
    );
    let (i, b, ib) = (
        "[font-style=\"italic\"]",
        "[font-weight=\"bold\"]",
        "[font-style=\"italic\" font-weight=\"bold\"]",
    );
    assert_eq!(
        styled(&x, 1),
        vec![
            format!("{ib}la"),
            format!("{b}le"),
            format!("{b}li"),
            format!("{ib}lo"),
            format!("{i}lu"),
            "ma".to_string(),
            format!("{b}me"),
            "mi".to_string(),
            "mo".to_string(),
        ]
    );
    assert_eq!(
        styled(&x, 2),
        vec![
            format!("{i}aa"),
            "bb".to_string(),
            format!("{ib}cc"),
            "dd".to_string(),
            format!("{i}ee"),
        ]
    );
    // Read in lyric mode (`\addlyrics`).
    let y = xml("\\score { \\new Staff { c''4 d'' e'' f'' } \\addlyrics { \
         \\override LyricText.font-shape = #'italic aa \
         \\once \\override LyricText.font-series = #'bold bb \
         \\revert LyricText.font-shape cc dd } \\layout {} }");
    assert_eq!(
        styled(&y, 1),
        vec![
            format!("{i}aa"),
            format!("{ib}bb"),
            "cc".to_string(),
            "dd".to_string()
        ]
    );
}

#[test]
fn vocal_names_name_parts_without_an_instrument_name() {
    // Checked against LilyPond 2.26 (SVG): `instrumentName` wins over `vocalName` when both
    // are set, in `\with` and with `\set Staff.`; the short names likewise.
    let x = xml(
        "\\score { << \
         \\new Staff \\with { vocalName = \"Soprano\" shortVocalName = \"S.\" } { c''1 } \
         \\new Staff \\with { instrumentName = \"Violin\" vocalName = \"Alto\" \
           shortInstrumentName = \"Vl.\" shortVocalName = \"A.\" } { c''1 } \
         \\new Staff { \\set Staff.vocalName = \"Tenor\" c'1 } \
         \\new Staff { \\set Staff.instrumentName = \"Cello\" \\set Staff.vocalName = \"Bass\" c1 } \
         >> \\layout {} }",
    );
    let names: Vec<&str> = x
        .split("<part-name>")
        .skip(1)
        .map(|s| &s[..s.find('<').unwrap()])
        .collect();
    assert_eq!(names, ["Soprano", "Violin", "Tenor", "Cello"]);
    let abbr: Vec<&str> = x
        .split("<part-abbreviation>")
        .skip(1)
        .map(|s| &s[..s.find('<').unwrap()])
        .collect();
    assert_eq!(abbr, ["S.", "Vl."]);
}

/// The parser keeps a verse holding `\override LyricText #'font-shape = …` (the property as a
/// quoted symbol, which LilyPond 2.26 accepts) as text. Its words are still read in lyric
/// mode: no brace or command is sung and the stanza label stays.
#[test]
fn a_verse_kept_as_text_sings_only_its_words() {
    let x = xml(concat!(
        "verse = \\lyricmode { \\set stanza = \"1.\" \\override LyricText #'font-shape = #'italic one two three four }\n",
        "\\score { << \\new Staff { \\new Voice = \"mel\" { c'4 d'4 e'4 f'4 } }\n",
        "\\new Lyrics \\lyricsto \"mel\" \\verse >> \\layout {} }",
    ));
    assert_eq!(verse(&x, 1), strs(&["one", "two", "three", "four"]));
    assert_eq!(x.matches("<lyric number=\"1\" name=\"1.\">").count(), 4);
    assert!(!x.contains("<text>{</text>"), "{x}");
}

/// In lyric mode `ignoreMelismata=` is one syllable, so LilyPond refuses `\set
/// ignoreMelismata=##t` there ("not a key"). The export and the interpretation refuse the
/// source instead of singing the property or losing the verse.
fn refused(body: &str) {
    let source = format!("\\version \"2.24.0\"\n\\language \"english\"\n{body}\n");
    let e = export_source(&source).expect_err(body);
    assert!(e.to_string().contains("glued to ="), "{body}: {e}");
    let e = interpret_source(&source).err().expect(body);
    assert!(e.to_string().contains("glued to ="), "{body}: {e}");
}

#[test]
fn a_glued_setting_in_lyricsto_braces_is_refused() {
    refused(concat!(
        "\\score { << \\new Staff { \\new Voice = \"mel\" { c'4( d'4) e'4 f'4 } }\n",
        "\\new Lyrics \\lyricsto \"mel\" { \\set stanza = \"1.\" \\set ignoreMelismata=##t one two three four }\n",
        ">> \\layout {} }",
    ));
}

#[test]
fn a_glued_setting_in_lyricsto_lyricmode_is_refused() {
    refused(concat!(
        "\\score { << \\new Staff { \\new Voice = \"mel\" { c'4( d'4) e'4 f'4 } }\n",
        "\\new Lyrics \\lyricsto \"mel\" \\lyricmode { \\set stanza = \"1.\" \\set ignoreMelismata=##t one two three four }\n",
        ">> \\layout {} }",
    ));
}

#[test]
fn a_glued_setting_in_addlyrics_is_refused() {
    refused(concat!(
        "\\score { \\new Staff { \\new Voice = \"mel\" { c'4( d'4) e'4 f'4 }\n",
        "\\addlyrics { \\set stanza = \"1.\" \\set ignoreMelismata=##t one two three four } }\n",
        "\\layout {} }",
    ));
}

#[test]
fn a_glued_setting_in_a_lyrics_variable_is_refused() {
    refused(concat!(
        "verse = \\lyrics { \\set stanza = \"1.\" \\set ignoreMelismata=##t one two three four }\n",
        "\\score { << \\new Staff { \\new Voice = \"mel\" { c'4( d'4) e'4 f'4 } }\n",
        "\\new Lyrics \\lyricsto \"mel\" \\verse >> \\layout {} }",
    ));
}

#[test]
fn a_glued_setting_in_a_lyricmode_variable_is_refused() {
    refused(concat!(
        "verse = \\lyricmode { \\set stanza = \"1.\" \\set ignoreMelismata=##t one two three four }\n",
        "\\score { << \\new Staff { \\new Voice = \"mel\" { c'4 d'4 e'4 f'4 } }\n",
        "\\new Lyrics \\lyricsto \"mel\" \\verse >> \\layout {} }",
    ));
}

/// Only a glued `=` is refused: with spaces, or with the value glued to a separate `=`,
/// the setting holds.
#[test]
fn a_spaced_setting_or_a_glued_value_is_read() {
    for setting in [
        "\\set ignoreMelismata = ##t",
        "\\set ignoreMelismata =##t",
        "\\set Lyrics.ignoreMelismata = ##t",
    ] {
        let x = xml(&format!(
            "\\score {{ << \\new Staff {{ \\new Voice = \"mel\" {{ c'4( d'4) e'4 f'4 }} }}\n\\new Lyrics \\lyricsto \"mel\" {{ {setting} one two three four }} >> \\layout {{}} }}"
        ));
        assert_eq!(
            verse(&x, 1),
            strs(&["one", "two", "three", "four"]),
            "{setting}"
        );
    }
}
