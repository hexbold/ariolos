//! Export-mode readings (`parse_export`) beyond the editor's subset that the LilyPond import
//! and the MusicXML exporter rely on, each checked against LilyPond 2.26 (engraving and MIDI
//! of the same input).

use ariolos_score::{parse_export, print_score, Category};

const HEAD: &str = "\\language \"english\"\n\n";

/// The export model printed, without the language line.
fn printed(body: &str) -> String {
    let ex = parse_export(&format!("{HEAD}{body}")).expect("parsed");
    let text = print_score(&ex.parsed.score).expect("printed");
    text.strip_prefix(HEAD).expect("language first").to_string()
}

/// The findings as (rule, where, detail).
fn findings(body: &str) -> Vec<(&'static str, String, String)> {
    let ex = parse_export(&format!("{HEAD}{body}")).expect("parsed");
    ex.parsed
        .findings
        .iter()
        .map(|f| (f.rule, f.location.clone(), f.detail.clone()))
        .collect()
}

fn refusal(body: &str) -> Category {
    parse_export(&format!("{HEAD}{body}"))
        .expect_err("refused")
        .category()
}

#[test]
fn q_and_bare_durations_repeat_only_their_own_definition() {
    // LilyPond fills them in per score in the order the music plays (`\va \vc \vb` plays
    // <d' f'> for vc's q); the definition read where it stands cannot know that.
    let body = "va = { <c' e'>2 <d' f'>2 | }\nvb = { <g' b'>2 <a' c''>2 | }\nvc = { q2 q2 | }\n\
                vd = { 2 4 4 | }\nve = { <c' e'>2 q2 | g'2 4 4 }\n";
    let text = printed(body);
    assert!(text.contains("vc = { q2 q2 | }"), "{text}");
    assert!(text.contains("vd = { 2 4 4 | }"), "{text}");
    assert!(
        text.contains("ve = { <c' e'>2 <c' e'>2 | g'2 g'4 g'4 }"),
        "{text}"
    );
    let unresolved: Vec<(String, String)> = findings(body)
        .into_iter()
        .filter(|f| f.0 == "L1.unresolved")
        .map(|f| (f.1, f.2))
        .collect();
    let want = [
        ("vc", "q"),
        ("vc", "q"),
        ("vd", "duration"),
        ("vd", "duration"),
        ("vd", "duration"),
    ];
    let want: Vec<(String, String)> = want
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(unresolved, want);
    // `\beamExceptions` reads only the rhythm of its music: no note needed before it, and
    // nothing left to repeat after it.
    let rhythm = printed(
        "\\score { { \\set Timing.beamExceptions = \\beamExceptions { 8[ 8 8] } 4 c'8 4 } }\n",
    );
    assert!(
        rhythm.contains("\\beamExceptions { c'8[ c'8 c'8] } 4 c'8 c'4"),
        "{rhythm}"
    );
    // The \score starts afresh too: LilyPond warns "Bad chord repetition" and plays nothing.
    let score = printed("x = { <g' b'>1 }\n\\score { { q4 <c' e'>4 q2 } }\n");
    assert!(score.contains("{ q4 <c' e'>4 <c' e'>2 }"), "{score}");
}

#[test]
fn language_inside_music_is_refused() {
    for body in [
        "m = { \\language \"deutsch\" es'4 }\n",
        "\\score { { \\language \"deutsch\" es'4 } }\n",
        "m.1 = { \\language \"deutsch\" es'4 }\n",
        "w = \\lyricmode { \\language \"deutsch\" la }\n",
    ] {
        assert_eq!(refusal(body), Category::Language, "{body}");
    }
    // Between definitions it is read.
    let ok = "\\language \"deutsch\"\nm = { es'4 }\n";
    assert_eq!(printed(ok), "m = { ef'4 }\n");
}

#[test]
fn comments_between_a_command_and_its_argument_move_before_it() {
    // LilyPond's lexer skips them: the repeat keeps its body and its endings.
    let text =
        printed("m = { c''1 |\n  \\repeat unfold 2 % played twice\n  { d''1 | }\n  e''1 | }\n");
    assert_eq!(
        text,
        "m = {\n  c''1 |\n  % played twice\n  \\repeat unfold 2 { d''1 | }\n  e''1 |\n}\n"
    );
    let text = printed(
        "m = { \\repeat volta % twice\n 2 { d''1 | } % body\n % endings\n \\alternative % two\n \
         { { e''1 | } { f''1 | } } g''1 | }\n",
    );
    assert!(
        text.contains(
            "% endings\n  % two\n  \\repeat volta 2 { d''1 | } \\alternative { { e''1 | } { f''1 | } }"
        ),
        "{text}"
    );
    // A comment after the body that no \alternative follows stays where it is.
    let text = printed("m = { \\repeat volta 2 { d''1 | } % body\n g''1 | }\n");
    assert!(
        text.contains("\\repeat volta 2 { d''1 | }\n  % body\n  g''1 |"),
        "{text}"
    );
    let text = printed(
        "m = { c''2 \\tuplet 3/2 % triplet\n { d''4 e'' f'' } | \\grace %{ g %} { b'16 } d''1 }\n",
    );
    assert!(
        text.contains("% triplet\n  \\tuplet 3/2 { d''4 e''4 f''4 } |"),
        "{text}"
    );
    assert!(text.contains("%{ g %}\n  \\grace { b'16 } d''1"), "{text}");
    let text = printed("m = \\relative c'' % start high\n{ c2 d | e1 | }\n");
    assert_eq!(text, "% start high\nm = { c''2 d''2 | e''1 | }\n");
    let text = printed(
        "\\score { \\new Staff % the tune\n \\with { midiInstrument = \"flute\" } % w\n { c'1 } }\n",
    );
    assert!(
        text.contains(
            "% the tune\n  % w\n  \\new Staff \\with { midiInstrument = \"flute\" } { c'1 }"
        ),
        "{text}"
    );
}

#[test]
fn post_events_after_braces_go_where_lilypond_engraves_them() {
    // `{ e4 g4 } ->` is `{ e4 g4-> }`, also nested and for ties; after music that takes no
    // time last in the braces the post-event stands alone and goes onto the next event.
    let body = "m = { { e'4 g'4 } -> f'2 | { e'4 { g'4 a'4 } } ~ a'4 | { e'4 g'4 | } -> f'2 | \
                { e'4 r4 } \\p f'2 }\n";
    assert_eq!(
        printed(body),
        "m = { { e'4 g'4-> } f'2 | { e'4 { g'4 a'4~ } } a'4 | { e'4 g'4 | } f'2-> | { e'4 r4\\p } f'2 }\n"
    );
    // After a reference, << >> or \repeat it is not clear on which event: dropped, a finding.
    for body in [
        "v = { e'4 }\nm = { \\v -> f'4 }\n",
        "m = { << { e'4 } >> -> f'4 }\n",
        "m = { \\repeat volta 2 { e'4 } -> f'4 }\n",
    ] {
        assert!(
            findings(body)
                .iter()
                .any(|f| f.0 == "L1.unattached_post" && f.1 == "m"),
            "{body}"
        );
        assert!(!printed(body).contains("->"), "{body}");
    }
}

#[test]
fn a_standalone_post_event_before_a_whole_bar_rest_is_not_moved_onto_it() {
    // LilyPond engraves `| -> R2` elsewhere than `R2->`.
    let found = findings("m = { \\time 2/4 c'4 d'4 | -> R2 | g'2 }\n");
    assert!(found
        .iter()
        .any(|f| f.0 == "L1.unattached_post" && f.2 == "before this music"));
}

#[test]
fn empty_chords_take_no_time() {
    // `<>\p c'4` is `c'4\p` (LilyPond's MIDI: the \p on c', nothing in between).
    let body = "m = { \\time 4/4 <>\\p c'4 d'4 <>\\< \\clef bass e4 f4 | g1 }\n";
    assert_eq!(
        printed(body),
        "m = { \\time 4/4 c'4\\p d'4 \\clef bass e4\\< f4 | g1 }\n"
    );
    assert!(findings(body).iter().any(|f| f.0 == "L1.late_post"));
    // With nothing after it in its music it stays, printed with a length LilyPond ignores.
    assert_eq!(printed("cue = { <>^\"cue\" }\n"), "cue = { <>4^\"cue\" }\n");
    // A chord with notes is what `q` repeats, not `<>`.
    assert_eq!(
        printed("m = { <c' e'>4 <>\\p q4 }\n"),
        "m = { <c' e'>4 <c' e'>4\\p }\n"
    );
    // The editor's parse does not read it: a text-only bar, free text outside bars.
    let editor = ariolos_score::parse(&format!(
        "{HEAD}m.1 = {{ <>\\p c'4 }}\nm = {{ <>\\p c'4 }}\n"
    ))
    .expect("parsed");
    let printed = print_score(&editor).unwrap();
    assert!(printed.contains("m = { <>\\p c'4 }"), "{printed}");
    assert!(matches!(
        &editor.measures[0].bars["m"],
        ariolos_score::model::Bar::TextOnly(b) if b.reason == "empty chord <>"
    ));
}

#[test]
fn reset_relative_octave_sets_the_reference_pitch() {
    // LilyPond 2.26 plays c'' d'' c'' e'' (MIDI 72 74 72 76).
    assert_eq!(
        printed("m = \\relative { \\time 4/4 c''1 | d2 \\resetRelativeOctave c'' c2 e2 }\n"),
        "m = { \\time 4/4 c''1 | d''2 c''2 e''2 }\n"
    );
    // Outside \relative it does nothing.
    assert_eq!(
        printed("m = { d''2 \\resetRelativeOctave c'' c'2 }\n"),
        "m = { d''2 c'2 }\n"
    );
}

#[test]
fn addlyrics_with_settings_is_refused() {
    assert_eq!(
        refusal("\\score { \\new Staff { c'4 } \\addlyrics \\with { fontSize = #2 } { a } }\n"),
        Category::Malformed
    );
}

#[test]
fn strings_keep_lilypond_escapes() {
    // LilyPond prints `x y` (a tab), `A B` (a line feed) and keeps `\x`.
    let text = printed(
        "m = { c'4^\"x\\ty\" \\tempo \"Allegro\\tvivace\" 4 = 120 d'4_\"A\\nB\" e'4^\"a\\xb\" }\n",
    );
    assert_eq!(
        text,
        "m = { c'4^\"x\\ty\" \\tempo \"Allegro\\tvivace\" 4 = 120 d'4_\"A\\nB\" e'4^\"a\\\\xb\" }\n"
    );
}
