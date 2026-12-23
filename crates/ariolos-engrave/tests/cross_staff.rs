//! Voices that move between the staves of a piano staff (`\change Staff`): where their notes
//! stand, which way they stem, and the signs they print.

use ariolos_engrave::front;
use ariolos_engrave::ir::Piece;
use ariolos_engrave::notation::{self, Dir, Item, Sign, VoiceNotation};

/// One bar of piano; `<lower>` and `<upper>` stand for the changes.
fn piano(upper: &str, lower: &str) -> String {
    let bar = |s: &str| {
        s.replace("<lower>", r#"\change Staff = "lower""#)
            .replace("<upper>", r#"\change Staff = "upper""#)
    };
    format!(
        r#"\version "2.26.0"
\language "english"
\header {{ tagline = ##f }}
upper.1 = {{ {} }}
lower.1 = {{ {} }}
upper = {{ \clef treble \key c \major \time 4/4 \upper.1 | }}
lower = {{ \clef bass \key c \major \time 4/4 \lower.1 | }}
\score {{
  \new PianoStaff \with {{ midiInstrument = "acoustic grand" }} <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {{}} \midi {{}}
}}"#,
        bar(upper),
        bar(lower)
    )
}

fn build(upper: &str, lower: &str) -> Piece {
    let (piece, warnings) = front::build(&piano(upper, lower)).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    piece
}

fn voices(piece: &Piece) -> Vec<VoiceNotation> {
    notation::notate(piece).measures[0].voices.clone()
}

fn staves(piece: &Piece, voice: usize) -> Vec<usize> {
    let vm = &piece.measures[0].voices[voice];
    vm.events.iter().map(|e| piece.staff_of(voice, e)).collect()
}

fn stems(v: &VoiceNotation) -> String {
    v.events
        .iter()
        .map(|e| match e.stem {
            Some(Dir::Up) => 'u',
            Some(Dir::Down) => 'd',
            None => '-',
        })
        .collect()
}

fn heads(v: &VoiceNotation) -> Vec<(i32, Option<Sign>)> {
    let mut out = Vec::new();
    for e in &v.events {
        if let Item::Chord(hs) = &e.item {
            out.extend(hs.iter().map(|h| (h.pos, h.accidental.map(|a| a.sign))));
        }
    }
    out
}

#[test]
fn notes_stand_on_the_staff_of_the_change_under_its_clef() {
    let p = build("c''4 <lower> c4 r4 <upper> c''4", "s1");
    assert_eq!(staves(&p, 0), [0, 1, 1, 0]);
    // c is the second space of the bass staff, c'' the third of the treble staff.
    let pos: Vec<i32> = heads(&voices(&p)[0]).iter().map(|h| h.0).collect();
    assert_eq!(pos, [1, -1, 1]);
    // A clef change of the visited staff counts for the visitor.
    let p = build("c''2 <lower> c'4 c'4 <upper>", r"s2. \clef treble s4");
    let pos: Vec<i32> = heads(&voices(&p)[0]).iter().map(|h| h.0).collect();
    assert_eq!(pos, [1, 6, -6]);
    // The branches of a group start where the voice is.
    let p = build(
        r"<lower> << { g4 <upper> c''4 } \\ { c2 } >> e2 <upper>",
        "s1",
    );
    assert_eq!(staves(&p, 0), [1, 0, 1, 1]);
    let p = build("c''2 c''2", "<upper> c'2 <lower> c2");
    assert_eq!(staves(&p, 1), [0, 1]);
}

#[test]
fn a_visiting_grace_note_comes_after_the_first_clef() {
    let bar = r"\grace { d''16 } <lower> \grace { d'16 } g2 <upper> c''2";
    let p = build(bar, "c1");
    assert_eq!(staves(&p, 0), [0, 1, 1, 0]);
    let pos: Vec<i32> = heads(&voices(&p)[0]).iter().map(|h| h.0).collect();
    assert_eq!(pos, [2, 7, 3, 1]);
}

#[test]
fn a_bar_that_does_not_come_home_or_names_no_staff_of_the_pair_is_refused() {
    for bar in [
        "c''2 <lower> c2",
        r#"c''2 \change Staff = "left" c'2"#,
        r"c''2 \grace { d''16 <lower> g16 } c4 <upper> c''4",
    ] {
        let e = front::build(&piano(bar, "c1")).unwrap_err();
        assert_eq!(e.code, "front.staff_change", "{bar}");
    }
}

#[test]
fn accidentals_hold_on_the_staff_they_stand_on() {
    // The f sharp of the right hand on the lower staff holds for the left hand there, not on
    // its own staff.
    let p = build("fs'4 <lower> fs4 <upper> fs'4 f'4", "s2 fs4 f4");
    let v = voices(&p);
    let signs = |v| heads(v).iter().map(|h| h.1).collect::<Vec<_>>();
    use Sign::{Natural, Sharp};
    assert_eq!(
        signs(&v[0]),
        [Some(Sharp), Some(Sharp), None, Some(Natural)]
    );
    assert_eq!(signs(&v[1]), [None, Some(Natural)]);
}

#[test]
fn a_beam_over_both_staves_runs_between_them() {
    let p = build("c''8 g'8 <lower> e8 c8 <upper> c''2", "s1");
    let v = &voices(&p)[0];
    assert_eq!(v.beams[0].events, [0, 1, 2, 3]);
    assert!(v.beams[0].knee);
    assert_eq!(stems(v), "dduud");
    // From the lower staff, the other way round.
    let p = build("s1", "c8 g8 <upper> e'8 c''8 <lower> c2");
    assert!(voices(&p)[1].beams[0].knee);
    assert_eq!(stems(&voices(&p)[1]), "uuddu");
    // A beam of visitors alone is an ordinary one.
    let p = build("c''2 <lower> c8 e8 g8 b8 <upper>", "s1");
    assert!(voices(&p)[0].beams.iter().all(|b| !b.knee));
    // Over a second voice of the upper staff all stems go up.
    let p = build(r"<< { c''8 g'8 <lower> e8 c8 } \\ { e'2 } >> c''2", "s1");
    let v = &voices(&p)[0];
    assert!(!v.beams[0].knee);
    assert_eq!(&stems(v)[..4], "uuuu");
}

#[test]
fn a_visitor_and_the_music_it_meets_stem_apart() {
    // Low notes that would stem up and high ones that would stem down.
    let p = build("c''2 <lower> b4 a4 <upper>", "c4 c4 c,4 c,4");
    let v = voices(&p);
    assert_eq!(stems(&v[0]), "duu");
    assert_eq!(stems(&v[1]), "uudd");
    // Alone it stands as in a single voice.
    let p = build("c''2 <lower> b4 c4 <upper>", "s1");
    assert_eq!(stems(&voices(&p)[0]), "ddu");
    // From below it takes the lower side.
    let p = build("c''2 d'2", "c2 <upper> g'2 <lower>");
    let v = voices(&p);
    assert_eq!((stems(&v[0]).as_str(), stems(&v[1]).as_str()), ("du", "ud"));
    // Two voices that visit together keep their sides.
    let p = build(r"c''2 <lower> << { g2 } \\ { e2 } >> <upper>", "c,1");
    assert_eq!(&stems(&voices(&p)[0])[1..], "ud");
    // The whole-bar rest of the other hand moves aside.
    let p = build("c''2 <lower> c2 <upper>", "R1");
    let v = voices(&p);
    assert_eq!(v[1].events[0].voice_dir, Some(Dir::Down));
    assert_eq!(v[0].events[1].stem, Some(Dir::Up));
}

#[test]
fn music_without_a_change_keeps_its_sides() {
    let p = build("c''8 g'8 e'8 c'8 c''2", "R1");
    let v = voices(&p);
    assert!(v.iter().flat_map(|v| &v.beams).all(|b| !b.knee));
    assert_eq!(v[1].events[0].voice_dir, None);
}
