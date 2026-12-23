//! Front end: strict Ariolos notation to the engraving IR.

use ariolos_engrave::front::build;
use ariolos_engrave::ir::*;
use ariolos_engrave::scene::TextStyle;
use ariolos_engrave::Error;
use ariolos_score::frac::Frac;

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

fn ok(body: &str) -> (Piece, Vec<Error>) {
    build(&format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("refused: {e}"))
}

fn ok_quiet(body: &str) -> Piece {
    let (piece, warnings) = ok(body);
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    piece
}

fn refused(body: &str) -> Error {
    match build(&format!("{HEAD}{body}")) {
        Ok(_) => panic!("built, expected a refusal"),
        Err(e) => e,
    }
}

/// One staff showing assembly `name`.
fn one_staff(bars: &str, name: &str, assembly: &str) -> String {
    format!("{bars}\n{name} = {{ {assembly} }}\n\\score {{ \\new Staff \\{name} \\layout {{}} \\midi {{}} }}\n")
}

fn q(n: i128, d: i128) -> Frac {
    Frac::new(n, d).unwrap()
}

/// `step` 0 = C .. 6 = B.
fn pt(step: u8, alter: i8, octave: i8) -> Pitch {
    Pitch { octave, step, alter }
}

fn head(p: Pitch) -> Head {
    Head { sound: Sound::Pitch(p), accidental: AccidentalRequest::Auto, tie: false, tie_side: Side::Auto }
}

fn wr(base: i8, dots: u8) -> Written {
    Written { base, dots }
}

fn src(stream: &str, label: u32, index: u32) -> SrcRef {
    SrcRef { stream: stream.into(), label, index }
}

fn ev(onset: Frac, dur: Frac, written: Written, kind: EventKind, marks: Vec<Mark>, src: SrcRef) -> Event {
    Event {
        onset,
        grace_before: Frac::ZERO,
        dur,
        written,
        kind,
        rest_at: None,
        staff: None,
        sub: 0,
        grace: None,
        marks,
        beam: None,
        beam_holds: false,
        part_label: None,
        src,
    }
}

/// A text mark of one run.
fn text(words: &str, style: TextStyle, side: Side) -> Mark {
    Mark::Text { runs: vec![TextRun { text: words.into(), style }], side }
}

fn chord(ps: &[Pitch]) -> EventKind {
    EventKind::Chord(ps.iter().copied().map(head).collect())
}

/// Onset, length, branch and grace of every event of one voice in one measure.
fn timing(m: &Measure, voice: usize) -> Vec<(Frac, Frac, u8, Option<GraceKind>)> {
    m.voices[voice].events.iter().map(|e| (e.onset, e.dur, e.sub, e.grace)).collect()
}

fn single_pitches(m: &Measure, voice: usize) -> Vec<Pitch> {
    m.voices[voice]
        .events
        .iter()
        .map(|e| match &e.kind {
            EventKind::Chord(h) => h[0].pitch().expect("a pitch"),
            other => panic!("not a note: {other:?}"),
        })
        .collect()
}

#[test]
fn single_staff_exact() {
    let src_text = r#"\version "2.26.0"
\language "english"
\header { title = "Little \"Tune\"" composer = "A. Composer" tagline = ##f }
mel.1 = { c'4-.\p( d'8 e'8 <c' e' g'>4) r4 }
mel.2 = { R1 }
melody = { \clef treble \key d \major \time 4/4 \tempo "Andante" 4 = 72 \mel.1 | \mel.2 | \bar "|." }
\score { \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \melody \layout {} \midi {} }
"#;
    let (piece, warnings) = build(src_text).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let attrs = StaffAttrs { clef: Clef::Treble, clef_change: false, key: KeySig { fifths: 2 }, key_change: false, ottava: 0, ottava_change: false };
    let c4 = pt(0, 0, 4);
    let expected = Piece {
        header: Header {
            title: Some("Little \"Tune\"".into()),
            composer: Some("A. Composer".into()),
            ..Header::default()
        },
        staves: vec![Staff {
            name: Some("Flute".into()),
            short_name: Some("Fl.".into()),
            kind: StaffKind::Pitched,
            lines: 5,
            merged_into: None,
        }],
        groups: vec![],
        voices: vec![Voice { stream: "mel".into(), staff: 0, role: None, pedal: false }],
        measures: vec![
            Measure {
                label: 1,
                length: q(1, 1),
                time: TimeSig { groups: vec![4], den: 4 },
                time_change: false,
                staves: vec![attrs],
                bar_end: BarLine::Single,
                tempo: Some(Tempo { text: Some("Andante".into()), beat: Some((wr(2, 0), TempoRate::One(72))) }),
                mark: None,
                bar_marks: vec![],
                clef_changes: vec![],
                ottava_changes: vec![],
                tempo_changes: vec![],
                voices: vec![VoiceMeasure {
                    voice: 0,
                    events: vec![
                        ev(
                            q(0, 1),
                            q(1, 4),
                            wr(2, 0),
                            chord(&[c4]),
                            vec![
                                Mark::Articulation { name: "staccato".into(), side: Side::Auto },
                                Mark::Dynamic("p".into()),
                                Mark::SlurStart { side: Side::Auto },
                            ],
                            src("mel", 1, 0),
                        ),
                        ev(q(1, 4), q(1, 8), wr(3, 0), chord(&[pt(1, 0, 4)]), vec![], src("mel", 1, 1)),
                        ev(q(3, 8), q(1, 8), wr(3, 0), chord(&[pt(2, 0, 4)]), vec![], src("mel", 1, 2)),
                        ev(
                            q(1, 2),
                            q(1, 4),
                            wr(2, 0),
                            chord(&[c4, pt(2, 0, 4), pt(4, 0, 4)]),
                            vec![Mark::SlurEnd],
                            src("mel", 1, 3),
                        ),
                        ev(q(3, 4), q(1, 4), wr(2, 0), EventKind::Rest, vec![], src("mel", 1, 4)),
                    ],
                    tuplets: vec![],
                    grace_groups: vec![],
                }],
            },
            Measure {
                label: 2,
                length: q(1, 1),
                time: TimeSig { groups: vec![4], den: 4 },
                time_change: false,
                staves: vec![attrs],
                bar_end: BarLine::Final,
                tempo: None,
                mark: None,
                bar_marks: vec![],
                clef_changes: vec![],
                ottava_changes: vec![],
                tempo_changes: vec![],
                voices: vec![VoiceMeasure {
                    voice: 0,
                    events: vec![ev(q(0, 1), q(1, 1), wr(0, 0), EventKind::MeasureRest, vec![], src("mel", 2, 0))],
                    tuplets: vec![],
                    grace_groups: vec![],
                }],
            },
        ],
        lyrics: vec![],
        repeats: vec![],
    };
    assert_eq!(piece, expected);
    assert_eq!(piece.measures[0].voices[0].events[3].src.id(), "mel.1:3");
}

#[test]
fn piano_with_pedal() {
    let piece = ok_quiet(
        r#"
upper.1 = { e''2 d''2 }
lower.1 = { c4 e4 g4 c'4 }
pedal.1 = { s2\sustainOn s2\sustainOff\sustainOn }
upper.2 = { c''1 }
lower.2 = { c1 }
pedal.2 = { s1\sustainOff }
upper = { \clef treble \key c \major \time 4/4 \upper.1 | \upper.2 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lower.1 | \lower.2 | \bar "|." }
pianoPedal = { \time 4/4 \pedal.1 | \pedal.2 | \bar "|." }
\score {
  \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff << \new Voice = "leftHand" \lower \new Voice = "pedalControl" \pianoPedal >>
  >>
  \layout {} \midi {}
}
"#,
    );
    assert_eq!(piece.staves, vec![Staff { name: None, short_name: None, kind: StaffKind::Pitched, lines: 5, merged_into: None }; 2]);
    assert_eq!(
        piece.groups,
        vec![Group {
            kind: GroupKind::Brace,
            first: 0,
            last: 1,
            name: Some("Piano".into()),
            short_name: Some("Pno.".into())
        }]
    );
    assert_eq!(
        piece.voices,
        vec![
            Voice { stream: "upper".into(), staff: 0, role: None, pedal: false },
            Voice { stream: "lower".into(), staff: 1, role: None, pedal: false },
            Voice { stream: "pedal".into(), staff: 1, role: None, pedal: true },
        ]
    );
    let m1 = &piece.measures[0];
    assert_eq!(m1.staves[1].clef, Clef::Bass);
    assert_eq!(m1.voices.iter().map(|v| v.voice).collect::<Vec<_>>(), vec![0, 1, 2]);
    let pedal = &m1.voices[2].events;
    assert_eq!(pedal.len(), 2);
    assert!(pedal.iter().all(|e| e.kind == EventKind::Spacer));
    assert_eq!(pedal[0].marks, vec![Mark::SustainOn]);
    assert_eq!(pedal[1].marks, vec![Mark::SustainOff, Mark::SustainOn]);
    assert_eq!((pedal[1].onset, pedal[1].dur), (q(1, 2), q(1, 2)));
    assert_eq!(piece.measures[1].voices[2].events[0].marks, vec![Mark::SustainOff]);
    assert_eq!(piece.measures[1].bar_end, BarLine::Final);
}

#[test]
fn staff_group_choir_and_names() {
    let piece = ok_quiet(
        r#"
fl.1 = { c''1 }
vn.1 = { c''1 }
va.1 = { c'1 }
so.1 = { c''1 }
al.1 = { a'1 }
flute = { \clef treble \time 4/4 \fl.1 | }
violins = { \clef treble \time 4/4 \vn.1 | }
violas = { \clef alto \time 4/4 \va.1 | }
soprano = { \clef treble \time 4/4 \so.1 | }
alto = { \clef treble \time 4/4 \al.1 | }
\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flute
    \new StaffGroup \with { instrumentName = "Strings" } <<
      \new Staff \with { instrumentName = "Violins" shortInstrumentName = "Vln." } \violins
      \new Staff \with { instrumentName = "Violas" shortInstrumentName = "Vla." } \violas
    >>
    \new ChoirStaff <<
      \new Staff \with { instrumentName = "Soprano" } \soprano
      \new Staff \with { instrumentName = "Alto" } \alto
    >>
  >>
  \layout {} \midi {}
}
"#,
    );
    let names: Vec<(Option<&str>, Option<&str>)> =
        piece.staves.iter().map(|s| (s.name.as_deref(), s.short_name.as_deref())).collect();
    assert_eq!(
        names,
        vec![
            (Some("Flute"), Some("Fl.")),
            (Some("Violins"), Some("Vln.")),
            (Some("Violas"), Some("Vla.")),
            (Some("Soprano"), None),
            (Some("Alto"), None),
        ]
    );
    assert_eq!(
        piece.groups,
        vec![
            Group { kind: GroupKind::Bracket, first: 1, last: 2, name: Some("Strings".into()), short_name: None },
            Group { kind: GroupKind::ChoirBracket, first: 3, last: 4, name: None, short_name: None },
        ]
    );
    let streams: Vec<(&str, usize)> = piece.voices.iter().map(|v| (v.stream.as_str(), v.staff)).collect();
    assert_eq!(streams, vec![("fl", 0), ("vn", 1), ("va", 2), ("so", 3), ("al", 4)]);
    assert_eq!(piece.measures[0].staves[2].clef, Clef::Alto);
}

#[test]
fn two_voices_on_one_staff() {
    let piece = ok_quiet(
        r#"
sop.1 = { e''2 d''2 }
alt.1 = { c''4 b'4 s2 }
soprano = { \voiceOne \clef treble \key c \major \time 4/4 \sop.1 | \bar "|." }
alto = { \voiceTwo \clef treble \key c \major \time 4/4 \alt.1 | \bar "|." }
\score { \new Staff << \new Voice = "soprano" \soprano \new Voice = "alto" \alto >> \layout {} \midi {} }
"#,
    );
    assert_eq!(
        piece.voices,
        vec![
            Voice { stream: "sop".into(), staff: 0, role: Some(1), pedal: false },
            Voice { stream: "alt".into(), staff: 0, role: Some(2), pedal: false },
        ]
    );
    let m = &piece.measures[0];
    assert_eq!(m.voices[1].events[2].kind, EventKind::Spacer);
    assert_eq!(
        timing(m, 1),
        vec![(q(0, 1), q(1, 4), 0, None), (q(1, 4), q(1, 4), 0, None), (q(1, 2), q(1, 2), 0, None)]
    );

    let implicit = ok_quiet(r#"
sop.1 = { e''1 }
alt.1 = { c''1 }
soprano = { \clef treble \time 4/4 \sop.1 | }
alto = { \clef treble \time 4/4 \alt.1 | }
\score { \new Staff << \new Voice = "alto" \alto \new Voice = "soprano" \soprano >> }
"#);
    assert_eq!(implicit.voices.iter().find(|v| v.stream == "alt").unwrap().role, Some(1));
    assert_eq!(implicit.voices.iter().find(|v| v.stream == "sop").unwrap().role, Some(2));
}

#[test]
fn in_bar_polyphony() {
    let piece = ok_quiet(&one_staff(
        r#"up.1 = { c''4 << { e''2 d''4 } \\ { c''4 b'4 s4 } >> }"#,
        "upper",
        r#"\clef treble \time 4/4 \up.1 |"#,
    ));
    let m = &piece.measures[0];
    assert_eq!(
        timing(m, 0),
        vec![
            (q(0, 1), q(1, 4), 0, None),
            (q(1, 4), q(1, 2), 1, None),
            (q(3, 4), q(1, 4), 1, None),
            (q(1, 4), q(1, 4), 2, None),
            (q(1, 2), q(1, 4), 2, None),
            (q(3, 4), q(1, 4), 2, None),
        ]
    );
    let idx: Vec<u32> = m.voices[0].events.iter().map(|e| e.src.index).collect();
    assert_eq!(idx, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(m.voices[0].events[5].kind, EventKind::Spacer);
}

#[test]
fn tuplets_nested() {
    let piece = ok_quiet(&one_staff(
        r#"t.1 = { \tuplet 3/2 { c'8 d'8 e'8 } \tuplet 3/2 { f'8 \tuplet 3/2 { g'16 a'16 b'16 } c''8 } c''2 }"#,
        "tune",
        r#"\clef treble \time 4/4 \t.1 |"#,
    ));
    let m = &piece.measures[0];
    assert_eq!(
        timing(m, 0),
        vec![
            (q(0, 1), q(1, 12), 0, None),
            (q(1, 12), q(1, 12), 0, None),
            (q(1, 6), q(1, 12), 0, None),
            (q(1, 4), q(1, 12), 0, None),
            (q(1, 3), q(1, 36), 0, None),
            (q(13, 36), q(1, 36), 0, None),
            (q(7, 18), q(1, 36), 0, None),
            (q(5, 12), q(1, 12), 0, None),
            (q(1, 2), q(1, 2), 0, None),
        ]
    );
    assert_eq!(
        m.voices[0].tuplets,
        vec![
            TupletSpan { first: 0, last: 2, actual: 3, normal: 2 },
            TupletSpan { first: 3, last: 7, actual: 3, normal: 2 },
            TupletSpan { first: 4, last: 6, actual: 3, normal: 2 },
        ]
    );
    let written: Vec<Written> = m.voices[0].events.iter().map(|e| e.written).collect();
    assert_eq!(written[0], wr(3, 0));
    assert_eq!(written[4], wr(4, 0));
}

#[test]
fn grace_notes() {
    let piece = ok_quiet(&one_staff(
        r#"g.1 = { \grace { c''16 d''16 } e''4 \acciaccatura { f''8 } e''4 \appoggiatura { g''8 } f''2 }"#,
        "tune",
        r#"\clef treble \time 4/4 \g.1 |"#,
    ));
    let m = &piece.measures[0];
    let z = q(0, 1);
    assert_eq!(
        timing(m, 0),
        vec![
            (z, z, 0, Some(GraceKind::Grace)),
            (z, z, 0, Some(GraceKind::Grace)),
            (z, q(1, 4), 0, None),
            (q(1, 4), z, 0, Some(GraceKind::Acciaccatura)),
            (q(1, 4), q(1, 4), 0, None),
            (q(1, 2), z, 0, Some(GraceKind::Appoggiatura)),
            (q(1, 2), q(1, 2), 0, None),
        ]
    );
    assert_eq!(m.voices[0].events[0].written, wr(4, 0));
    assert_eq!(m.voices[0].events[6].src, src("g", 1, 6));
}

#[test]
fn ties_and_accidentals_in_chords() {
    let piece = ok_quiet(&one_staff(
        "c.1 = { <c' e'>2~ <c' e'>4 <c'~ e' gs'!>4 }\nc.2 = { <c' g'?>2 c'2~ }\nc.3 = { c'1 }",
        "tune",
        r#"\clef treble \time 4/4 \c.1 | \c.2 | \c.3 |"#,
    ));
    let heads = |m: usize, e: usize| match &piece.measures[m].voices[0].events[e].kind {
        EventKind::Chord(h) => h.clone(),
        other => panic!("{other:?}"),
    };
    let tied = |p: Pitch| Head { tie: true, ..head(p) };
    assert_eq!(heads(0, 0), vec![tied(pt(0, 0, 4)), tied(pt(2, 0, 4))]);
    assert_eq!(heads(0, 1), vec![head(pt(0, 0, 4)), head(pt(2, 0, 4))]);
    assert_eq!(
        heads(0, 2),
        vec![tied(pt(0, 0, 4)), head(pt(2, 0, 4)), Head { accidental: AccidentalRequest::Forced, ..head(pt(4, 1, 4)) },]
    );
    assert_eq!(heads(1, 0)[1], Head { accidental: AccidentalRequest::Cautionary, ..head(pt(4, 0, 4)) });
    assert_eq!(heads(1, 1), vec![tied(pt(0, 0, 4))]);
    assert!(piece.measures[0].voices[0].events.iter().all(|e| e.marks.is_empty()));
}

#[test]
fn pickup_measure() {
    let piece = ok_quiet(
        r#"
up.0 = { e''4 }
lo.0 = { r4 }
up.1 = { a''2 c'''4 }
lo.1 = { a,4 <e a c'>4 <e a c'>4 }
upper = { \clef treble \key a \minor \time 3/4 \partial 4 \up.0 | \up.1 | \bar "|." }
lower = { \clef bass \key a \minor \time 3/4 \partial 4 \lo.0 | \lo.1 | \bar "|." }
\score { \new PianoStaff << \new Staff \upper \new Staff \lower >> \layout {} \midi {} }
"#,
    );
    let ms = &piece.measures;
    assert_eq!((ms[0].label, ms[0].length), (0, q(1, 4)));
    assert_eq!((ms[1].label, ms[1].length), (1, q(3, 4)));
    assert_eq!(ms[0].time, TimeSig { groups: vec![3], den: 4 });
    assert!(!ms[1].time_change);
    assert_eq!(ms[0].staves[0].key, KeySig { fifths: 0 });
    assert_eq!(single_pitches(&ms[1], 0), vec![pt(5, 0, 5), pt(0, 0, 6)]);
}

#[test]
fn key_time_and_clef_changes() {
    let piece = ok_quiet(
        r#"
a.1 = { c'1 }
b.1 = { c1 }
a.2 = { \clef bass c1 }
b.2 = { c1 }
a.3 = { d2. }
b.3 = { d2. }
a.4 = { e2. \clef treble }
b.4 = { e2. }
a.5 = { fs'2. }
b.5 = { fs2. }
upper = { \clef treble \key c \major \time 4/4 \a.1 | \key c \major \a.2 | \time 3/4 \a.3 | \a.4 | \key d \major \a.5 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \b.1 | \b.2 | \time 3/4 \b.3 | \b.4 | \key d \major \b.5 | \bar "|." }
\score { << \new Staff \upper \new Staff \lower >> \layout {} \midi {} }
"#,
    );
    type Attrs = (Clef, bool, i8, bool);
    let summary: Vec<(u32, bool, Frac, Attrs, Attrs)> = piece
        .measures
        .iter()
        .map(|m| {
            let s =
                |i: usize| (m.staves[i].clef, m.staves[i].clef_change, m.staves[i].key.fifths, m.staves[i].key_change);
            (m.time.num(), m.time_change, m.length, s(0), s(1))
        })
        .collect();
    use Clef::{Bass, Treble};
    assert_eq!(
        summary,
        vec![
            (4, false, q(1, 1), (Treble, false, 0, false), (Bass, false, 0, false)),
            (4, false, q(1, 1), (Bass, true, 0, false), (Bass, false, 0, false)),
            (3, true, q(3, 4), (Bass, false, 0, false), (Bass, false, 0, false)),
            (3, false, q(3, 4), (Bass, false, 0, false), (Bass, false, 0, false)),
            (3, false, q(3, 4), (Treble, true, 2, true), (Bass, false, 2, true)),
        ]
    );
    assert_eq!(piece.measures[4].bar_end, BarLine::Final);
}

#[test]
fn clef_and_tempo_changes_inside_a_bar() {
    let piece = ok_quiet(
        r#"
a.1 = { c'4 d'4 \clef bass e4 \clef treble \clef treble f'8 \clef bass g8 }
b.1 = { c1 }
a.2 = { a4 \tempo "Meno mosso" 4 = 72 b4 \clef bass c'2 }
b.2 = { c4 \tempo "Meno mosso" 4 = 72 c4 \clef treble c'2 }
a.3 = { d2 d2 }
b.3 = { e2 e2 \clef bass }
a.4 = { f1 }
b.4 = { f1 }
upper = { \clef treble \key c \major \time 4/4 \tempo 4 = 96 \a.1 | \a.2 | \a.3 | \a.4 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \b.1 | \b.2 | \b.3 | \b.4 | \bar "|." }
\score { << \new Staff \upper \new Staff \lower >> \layout {} \midi {} }
"#,
    );
    use Clef::{Bass, Treble};
    let m = &piece.measures;
    // A change at 1/2, back at 3/4 (the restated treble is no change), bass again at 7/8.
    assert_eq!(
        m[0].clef_changes,
        vec![
            ClefChange { staff: 0, onset: q(1, 2), grace_before: Frac::ZERO, clef: Bass },
            ClefChange { staff: 0, onset: q(3, 4), grace_before: Frac::ZERO, clef: Treble },
            ClefChange { staff: 0, onset: q(7, 8), grace_before: Frac::ZERO, clef: Bass },
        ]
    );
    assert!(m[0].tempo_changes.is_empty());
    // The next measure starts with the last clef and prints no change at its bar line.
    assert_eq!((m[1].staves[0].clef, m[1].staves[0].clef_change), (Bass, false));
    // The same tempo written in two streams at one onset is one change; a clef equal to the
    // one in force (bass in bar 2 of the upper staff) is none.
    assert_eq!(
        m[1].tempo_changes,
        vec![(q(1, 4), Tempo { text: Some("Meno mosso".into()), beat: Some((wr(2, 0), TempoRate::One(72))) })]
    );
    assert_eq!(m[1].clef_changes, vec![ClefChange { staff: 1, onset: q(1, 2), grace_before: Frac::ZERO, clef: Treble }]);
    assert_eq!(m[0].tempo.as_ref().and_then(|t| t.beat).map(|(_, rate)| rate), Some(TempoRate::One(96)));
    // A clef at the end of a bar belongs to the next measure, as a change at its start.
    assert!(m[2].clef_changes.is_empty());
    assert_eq!((m[2].staves[1].clef, m[2].staves[1].clef_change), (Treble, false));
    assert_eq!((m[3].staves[1].clef, m[3].staves[1].clef_change), (Bass, true));

    // Two voices of one staff that change to different clefs at one onset are refused.
    let e = refused(
        r#"
sop.1 = { e''2 \clef treble d''2 }
alt.1 = { c''2 \clef bass b2 }
soprano = { \voiceOne \clef bass \key c \major \time 4/4 \sop.1 | \bar "|." }
alto = { \voiceTwo \clef bass \key c \major \time 4/4 \alt.1 | \bar "|." }
\score { \new Staff << \new Voice = "soprano" \soprano \new Voice = "alto" \alto >> \layout {} \midi {} }
"#,
    );
    assert_eq!(e.code, "front.clef", "{e}");
    // Different tempos at one onset are refused too.
    let e = refused(
        r#"
a.1 = { c'2 \tempo 4 = 60 c'2 }
b.1 = { c2 \tempo 4 = 66 c2 }
upper = { \clef treble \key c \major \time 4/4 \a.1 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \b.1 | \bar "|." }
\score { << \new Staff \upper \new Staff \lower >> \layout {} \midi {} }
"#,
    );
    assert_eq!((e.code, e.at.as_deref()), ("front.tempo", Some("b.1")), "{e}");
}

#[test]
fn tempo_text_alone_and_ranges() {
    let piece = ok_quiet(&one_staff(
        "a.1 = { c'2 \\tempo \"Più mosso\" c'2 }\na.2 = { c'2 \\tempo 4. = 40-46 c'2 }",
        "tune",
        r#"\clef treble \time 4/4 \tempo "Andante" \a.1 | \tempo "Lento" 4 = 60-70 \a.2 |"#,
    ));
    let m = &piece.measures;
    let text = |w: &str| Tempo { text: Some(w.into()), beat: None };
    assert_eq!(m[0].tempo, Some(text("Andante")));
    assert_eq!(m[0].tempo_changes, vec![(q(1, 2), text("Più mosso"))]);
    assert_eq!(m[1].tempo, Some(Tempo { text: Some("Lento".into()), beat: Some((wr(2, 0), TempoRate::Range(60, 70))) }));
    assert_eq!(m[1].tempo_changes, vec![(q(1, 2), Tempo { text: None, beat: Some((wr(2, 1), TempoRate::Range(40, 46))) })]);
    // A range takes the lower number first; a text alone holds a word.
    for (tempo, why) in [
        (r#"\tempo 4 = 70-60"#, "lower number first"),
        (r#"\tempo "Lento" 4 = 60-60"#, "lower number first"),
        (r#"\tempo " ""#, "hold a word"),
    ] {
        let e = refused(&one_staff("a.1 = { c'1 }", "tune", &format!(r#"\clef treble \time 4/4 {tempo} \a.1 |"#)));
        assert_eq!(e.code, "front.tempo", "{tempo}: {e}");
        assert!(e.message.contains(why), "{tempo}: {e}");
    }
}

#[test]
fn breath_marks_follow_the_event_before_them() {
    let piece = ok_quiet(&one_staff(
        r#"a.1 = { c'4 \breathe r4 \caesura \tuplet 3/2 { d'8 e'8 f'8 } \breathe << { g'4 \breathe } \\ { e'4 \caesura } >> }
a.2 = { \repeat tremolo 2 { c'16 e'16 } \breathe <c' e'>4 \clef bass \breathe c2 }"#,
        "tune",
        r#"\clef treble \time 4/4 \a.1 | \a.2 |"#,
    ));
    let breaths = |k: usize| -> Vec<(usize, u8, BreathKind)> {
        let v = &piece.measures[k].voices[0];
        v.events
            .iter()
            .enumerate()
            .flat_map(|(i, e)| e.marks.iter().filter_map(move |m| match m {
                Mark::Breath(b) => Some((i, e.sub, *b)),
                _ => None,
            }))
            .collect()
    };
    use BreathKind::{Caesura, Comma};
    // After the note, the rest, the tuplet's last note and in each voice of << \\ >>.
    assert_eq!(breaths(0), vec![(0, 0, Comma), (1, 0, Caesura), (4, 0, Comma), (5, 1, Comma), (6, 2, Caesura)]);
    // After a tremolo pair, a chord, and across a \clef.
    assert_eq!(breaths(1), vec![(1, 0, Comma), (2, 0, Comma)]);

    // Refused where nothing of the voice comes before it in the bar, and as a second sign.
    for (bar, why) in [
        (r#"\breathe c'1"#, "follows no note"),
        (r#"c'2 << { \breathe d'2 } \\ { b2 } >>"#, "follows no note"),
        (r#"c'2 << { d'2 } \\ { b2 } >> \breathe"#, "follows no note"),
        (r#"c'2 s2 \caesura"#, "follows no note"),
        (r#"c'2 \grace { d'16 } \breathe c'2"#, "follows no note"),
        (r#"c'2 \grace { d'16 \breathe } c'2"#, "follows no note"),
        (r#"c'2 \breathe \caesura c'2"#, "after another"),
    ] {
        let e = refused(&one_staff(&format!("a.1 = {{ {bar} }}"), "tune", r#"\clef treble \time 4/4 \a.1 |"#));
        assert_eq!((e.code, e.at.as_deref()), ("front.post", Some("a.1")), "{bar}: {e}");
        assert!(e.message.contains(why), "{bar}: {e}");
    }
    let e = refused(&one_staff("a.1 = { R1 \\breathe }", "tune", r#"\clef treble \time 4/4 \a.1 |"#));
    assert_eq!(e.code, "front.post", "{e}");
}

#[test]
fn repeats_and_bar_lines() {
    let bars = "r.1 = { c'1 }\nr.2 = { d'1 }\nr.3 = { e'1 }\nr.4 = { f'1 }\nr.5 = { g'1 }";
    let piece = ok_quiet(&one_staff(
        bars,
        "tune",
        r#"\clef treble \time 4/4 \repeat volta 2 { \r.1 | \r.2 | } \repeat volta 2 { \r.3 | } \r.4 | \bar "||" \r.5 | \bar "|.""#,
    ));
    let ends: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    assert_eq!(ends, vec![BarLine::Single, BarLine::RepeatBoth, BarLine::RepeatEnd, BarLine::Double, BarLine::Final]);

    let piece = ok_quiet(&one_staff(
        "r.1 = { c'1 }\nr.2 = { d'1 }\nr.3 = { e'1 }",
        "tune",
        r#"\clef treble \time 4/4 \r.1 | \repeat volta 3 { \r.2 | } \r.3 | \bar "|.""#,
    ));
    let ends: Vec<BarLine> = piece.measures.iter().map(|m| m.bar_end).collect();
    assert_eq!(ends, vec![BarLine::RepeatStart, BarLine::RepeatEnd, BarLine::Final]);
}

#[test]
fn marks_and_post_events() {
    let piece = ok_quiet(&one_staff(
        r#"m.1 = { c'4-.^>\p\< d'4_-\! e'4^"pizz."\f f'4_\markup { \italic "dolce" } }
m.2 = { c'4-3\fermata\> d'4\!\arpeggio e'4:32 f'4^\markup \italic "rit." }"#,
        "tune",
        r#"\clef treble \time 4/4 \m.1 | \m.2 |"#,
    ));
    let marks =
        |m: usize| -> Vec<Vec<Mark>> { piece.measures[m].voices[0].events.iter().map(|e| e.marks.clone()).collect() };
    let art = |n: &str, side: Side| Mark::Articulation { name: n.into(), side };
    assert_eq!(
        marks(0),
        vec![
            vec![
                art("staccato", Side::Auto),
                art("accent", Side::Above),
                Mark::Dynamic("p".into()),
                Mark::HairpinStart { crescendo: true }
            ],
            vec![art("tenuto", Side::Below), Mark::HairpinEnd],
            vec![text("pizz.", TextStyle::Regular, Side::Above), Mark::Dynamic("f".into())],
            vec![text("dolce", TextStyle::Italic, Side::Below)],
        ]
    );
    assert_eq!(
        marks(1),
        vec![
            vec![Mark::Fingering { fingers: vec![3], side: Side::Auto, head: None }, art("fermata", Side::Auto), Mark::HairpinStart { crescendo: false }],
            vec![Mark::HairpinEnd, Mark::Arpeggio],
            vec![Mark::Tremolo { division: 32 }],
            vec![text("rit.", TextStyle::Italic, Side::Above)],
        ]
    );
}

/// One 4/4 bar on one staff.
#[test]
fn every_hairpin_end_word_ends_the_hairpin() {
    for end in ["\\!", "\\endcr", "\\enddecr", "\\endcresc", "\\enddim", "\\enddecresc"] {
        let piece = ok_quiet(&one_bar(&format!("c'2\\< d'2{end}")));
        let marks: Vec<_> = piece.measures[0].voices[0].events.iter().map(|e| e.marks.clone()).collect();
        assert_eq!(marks, [vec![Mark::HairpinStart { crescendo: true }], vec![Mark::HairpinEnd]], "{end}");
    }
}

fn one_bar(bar: &str) -> String {
    one_staff(&format!("m.1 = {{ {bar} }}"), "tune", r#"\clef treble \time 4/4 \m.1 |"#)
}

fn finger(fingers: &[u8], side: Side, head: Option<u16>) -> Mark {
    Mark::Fingering { fingers: fingers.to_vec(), side, head }
}

#[test]
fn every_spelling_of_a_fingering_makes_its_mark() {
    let cases: &[(&str, &[u8], Side)] = &[
        ("-3", &[3], Side::Auto),
        ("^3", &[3], Side::Above),
        ("_3", &[3], Side::Below),
        ("-0", &[0], Side::Auto),
        ("-9", &[9], Side::Auto),
        (r#"\finger "4-5""#, &[4, 5], Side::Auto),
        (r#"^\finger "4-5""#, &[4, 5], Side::Above),
        (r#"_\finger "5-4""#, &[5, 4], Side::Below),
        (r#"^ \finger "4-5""#, &[4, 5], Side::Above),
        (r#"\finger"4-5""#, &[4, 5], Side::Auto),
        (r#"-\finger "4-5""#, &[4, 5], Side::Auto),
        (r#"\finger 3"#, &[3], Side::Auto),
        (r#"\finger3"#, &[3], Side::Auto),
        (r#"^\finger3"#, &[3], Side::Above),
        (r#"_\finger 3"#, &[3], Side::Below),
        (r#"\finger "3""#, &[3], Side::Auto),
        (r#"\finger "1-2-3""#, &[1, 2, 3], Side::Auto),
        (r#"\finger "1-2-3-4-5""#, &[1, 2, 3, 4, 5], Side::Auto),
        (r#"\finger "4-4""#, &[4, 4], Side::Auto),
        (r#"\finger "0-9""#, &[0, 9], Side::Auto),
        (r#"\finger "2 - 3""#, &[2, 3], Side::Auto),
    ];
    for (post, fingers, side) in cases {
        let piece = ok_quiet(&one_bar(&format!("c'1{post}")));
        assert_eq!(piece.measures[0].voices[0].events[0].marks, [finger(fingers, *side, None)], "{post}");
    }
}

#[test]
fn a_fingering_knows_the_chord_member_it_is_written_on() {
    let piece = ok_quiet(&one_bar(r#"<c' e'\finger "3-4" g'-5>2 <c'_1 e'>4\finger "1-2" <c' e'>4^3"#));
    let marks = |e: usize| piece.measures[0].voices[0].events[e].marks.clone();
    assert_eq!(marks(0), [finger(&[3, 4], Side::Auto, Some(1)), finger(&[5], Side::Auto, Some(2))]);
    assert_eq!(marks(1), [finger(&[1], Side::Below, Some(0)), finger(&[1, 2], Side::Auto, None)]);
    assert_eq!(marks(2), [finger(&[3], Side::Above, None)]);
    // Digits after `\finger` inside `< >` are its argument, whatever number they spell.
    let piece = ok_quiet(&one_bar(r#"<c'\finger 2 e'>2 <c' e'^\finger 4 g'\finger 3>2"#));
    let marks = |e: usize| &piece.measures[0].voices[0].events[e].marks;
    assert_eq!(*marks(0), [finger(&[2], Side::Auto, Some(0))]);
    assert_eq!(*marks(1), [finger(&[4], Side::Above, Some(1)), finger(&[3], Side::Auto, Some(2))]);
}

#[test]
fn a_rest_keeps_its_fingerings_a_spacer_and_a_whole_bar_rest_refuse_them() {
    let piece = ok_quiet(&one_bar(r#"r2-3 r2\finger "4-5""#));
    let marks = |e: usize| piece.measures[0].voices[0].events[e].marks.clone();
    assert_eq!(marks(0), [finger(&[3], Side::Auto, None)]);
    assert_eq!(marks(1), [finger(&[4, 5], Side::Auto, None)]);
    let end = ok_quiet(&one_bar(r#"c'2 \tuplet 3/2 { c'4 d'4 r4 }\finger "1-2""#));
    assert_eq!(end.measures[0].voices[0].events[3].marks, [finger(&[1, 2], Side::Auto, None)]);
    for (bar, code) in [
        ("s2-3 c'2", "front.fingering"),
        ("R1-4", "front.fingering"),
        (r#"s2\finger "4-5" c'2"#, "front.verbatim"),
        (r#"s2\finger 3 c'2"#, "front.verbatim"),
        (r#"R1\finger "4-5""#, "front.verbatim"),
        (r#"c'2 \tuplet 3/2 { c'4 d'4 s4 }\finger "1-2""#, "front.verbatim"),
        ("c'2 \\tuplet 3/2 { c'4 d'4 s4 }-3", "front.fingering"),
    ] {
        let e = refused(&one_bar(bar));
        assert_eq!((e.code, e.at.as_deref()), (code, Some("m.1")), "{bar}");
    }
}

#[test]
fn a_fingering_that_is_not_drawn_is_refused_with_both_forms() {
    for (bar, code) in [
        (r#"c'1\finger \markup { 4 }"#, "front.verbatim"),
        (r#"c'1\finger "a-b""#, "front.verbatim"),
        (r#"c'1\finger "4~5""#, "front.verbatim"),
        (r#"c'1\finger 16"#, "front.verbatim"),
        (r#"c'1^\rightHandFinger #2"#, "front.verbatim"),
        (r#"\finger "4-5" c'1"#, "front.verbatim"),
        (r#"\finger 3 c'1"#, "front.verbatim"),
        (r#"\rightHandFinger #2 c'1"#, "front.verbatim"),
        ("c'1-16", "front.fingering"),
    ] {
        let e = refused(&one_bar(bar));
        assert_eq!(e.code, code, "{bar}");
        assert!(e.message.contains("-3") && e.message.contains(r#"\finger "4-5""#), "{bar}: {}", e.message);
        assert!(!e.message.contains("not part of strict notation"), "{bar}: {}", e.message);
    }
    // Before its note the fault is the place, and the message says so.
    let e = refused(&one_bar(r#"\finger "4-5" c'1"#));
    assert!(e.message.contains("before its note") && e.message.contains("after the note"), "{}", e.message);
}

#[test]
fn a_refused_post_event_that_is_no_fingering_is_not_sent_to_the_fingering_forms() {
    let e = refused(&one_bar(r"c'2\parenthesize -. c'2"));
    assert_eq!(e.code, "front.verbatim");
    assert!(e.message.contains("not part of strict notation"), "{}", e.message);
    assert!(!e.message.contains("finger"), "{}", e.message);
}

#[test]
fn spelled_crescendo_and_tuplet_post_events() {
    let piece = ok_quiet(&one_staff(
        r#"m.1 = { c'2\cresc d'4 e'4\! }
m.2 = { \tuplet 3/2 { c'8( d'8 e'8 } \tuplet 3/2 { f'8 g'8 <a' c''>8 }~\p <a' c''>2\dim }
m.3 = { c'1\! }"#,
        "tune",
        r#"\clef treble \time 4/4 \m.1 | \m.2 | \m.3 |"#,
    ));
    let ev = |m: usize, e: usize| &piece.measures[m].voices[0].events[e];
    assert_eq!(ev(0, 0).marks, vec![Mark::TextSpan { kind: TextSpanKind::Cresc }]);
    assert_eq!(ev(0, 2).marks, vec![Mark::HairpinEnd]);
    assert_eq!(ev(1, 0).marks, vec![Mark::SlurStart { side: Side::Auto }]);
    assert!(ev(1, 1).marks.is_empty() && ev(1, 2).marks.is_empty() && ev(1, 3).marks.is_empty());
    // After the second group: tie and dynamic go to its last chord, as LilyPond adds them.
    assert_eq!(ev(1, 5).marks, vec![Mark::Dynamic("p".into())]);
    let EventKind::Chord(heads) = &ev(1, 5).kind else { panic!() };
    assert!(heads.iter().all(|h| h.tie));
    assert_eq!(ev(1, 6).marks, vec![Mark::TextSpan { kind: TextSpanKind::Dim }]);
    assert_eq!(ev(2, 0).marks, vec![Mark::HairpinEnd]);

    // A slur closed after the group ends at the group's last note.
    let piece = ok_quiet(&one_staff(
        r#"m.1 = { c'4( d'4 \tuplet 3/2 { e'8 f'8 g'8 } ) a'4 }"#,
        "tune",
        r#"\clef treble \time 4/4 \m.1 |"#,
    ));
    let marks: Vec<Vec<Mark>> = piece.measures[0].voices[0].events.iter().map(|e| e.marks.clone()).collect();
    let slur = Mark::SlurStart { side: Side::Auto };
    assert_eq!(marks, vec![vec![slur], vec![], vec![], vec![], vec![Mark::SlurEnd], vec![]]);
}

#[test]
fn tremolos() {
    let piece = ok_quiet(&one_staff(
        r#"t.1 = { \repeat tremolo 4 { c''16 e''16 } \repeat tremolo 2 { <c' e'>8\p g'8 } }
t.2 = { \repeat tremolo 8 { c''16 } c''4:32 \tuplet 3/2 { \repeat tremolo 2 { c'32 e'32 } c'8 c'8 } }"#,
        "tune",
        r#"\clef treble \time 4/4 \t.1 | \t.2 |"#,
    ));
    let m1 = &piece.measures[0].voices[0].events;
    let summary: Vec<(Frac, Frac, Written, Vec<Mark>)> =
        m1.iter().map(|e| (e.onset, e.dur, e.written, e.marks.clone())).collect();
    assert_eq!(
        summary,
        vec![
            (q(0, 1), q(1, 4), wr(1, 0), vec![Mark::TremoloPair { division: 16, start: true }]),
            (q(1, 4), q(1, 4), wr(1, 0), vec![Mark::TremoloPair { division: 16, start: false }]),
            (q(1, 2), q(1, 4), wr(1, 0), vec![Mark::TremoloPair { division: 8, start: true }, Mark::Dynamic("p".into())]),
            (q(3, 4), q(1, 4), wr(1, 0), vec![Mark::TremoloPair { division: 8, start: false }]),
        ]
    );
    assert_eq!(m1[2].kind, chord(&[pt(0, 0, 4), pt(2, 0, 4)]));
    assert_eq!(m1[3].src, src("t", 1, 3));
    let m2 = &piece.measures[1].voices[0].events;
    let summary: Vec<(Frac, Frac, Written, Vec<Mark>)> =
        m2.iter().map(|e| (e.onset, e.dur, e.written, e.marks.clone())).collect();
    assert_eq!(
        summary,
        vec![
            (q(0, 1), q(1, 2), wr(1, 0), vec![Mark::Tremolo { division: 16 }]),
            (q(1, 2), q(1, 4), wr(2, 0), vec![Mark::Tremolo { division: 32 }]),
            // In a triplet: each note shows an eighth and sounds a third of it.
            (q(3, 4), q(1, 24), wr(3, 0), vec![Mark::TremoloPair { division: 32, start: true }]),
            (q(19, 24), q(1, 24), wr(3, 0), vec![Mark::TremoloPair { division: 32, start: false }]),
            (q(5, 6), q(1, 12), wr(3, 0), vec![]),
            (q(11, 12), q(1, 12), wr(3, 0), vec![]),
        ]
    );
    assert_eq!(piece.measures[1].voices[0].tuplets, vec![TupletSpan { first: 2, last: 5, actual: 3, normal: 2 }]);
}

#[test]
fn rehearsal_marks_section_labels_and_grouped_time() {
    let piece = ok_quiet(&one_staff(
        "x.1 = { c'4 d'4 e'8 f'8 g'8 }\nx.2 = { c'4 d'4 e'8 f'8 g'8 }\nx.3 = { c'4 d'4 e'4. }",
        "tune",
        r#"\clef treble \time 2,2,3 7/8 \mark \default \x.1 | \sectionLabel "Chorus" \x.2 | \mark \default \x.3 |"#,
    ));
    let ms = &piece.measures;
    assert_eq!(ms[0].time, TimeSig { groups: vec![2, 2, 3], den: 8 });
    assert_eq!(ms[0].length, q(7, 8));
    let marks: Vec<Option<RehearsalMark>> = ms.iter().map(|m| m.mark.clone()).collect();
    assert_eq!(
        marks,
        vec![
            Some(RehearsalMark::Number(1)),
            Some(RehearsalMark::Label("Chorus".into())),
            Some(RehearsalMark::Number(2))
        ]
    );
}

/// A song: one staff with the voice "melody", then the given lyric lines.
fn song(bars: &str, verses: &str, lines: &str) -> String {
    format!(
        "{bars}\n{verses}\nmelody = {{ \\clef treble \\key c \\major \\time 4/4 {refs} }}\n\\score {{\n  <<\n    \\new Staff \\with {{ midiInstrument = \"choir aahs\" }} << \\new Voice = \"melody\" \\melody >>\n{lines}\n  >>\n  \\layout {{}} \\midi {{}}\n}}\n",
        refs = bars
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .map(|v| format!("\\{v} |"))
            .collect::<Vec<_>>()
            .join(" ")
    )
}

const ONE_LINE: &str = "    \\new Lyrics \\lyricsto \"melody\" \\verseOne";

fn at(measure: usize, event: usize) -> EventRef {
    EventRef { measure, voice: 0, event }
}

#[test]
fn layout_settings_are_skipped_with_warnings() {
    let (piece, warnings) = ok(r#"
mel.1 = { c'4 d'4 e'4 f'4 }
verseOne = \lyricmode { a b c d }
melody = { \clef treble \time 4/4 \mel.1 | }
\paper { indent = 0 }
\score {
  <<
    \new Staff \with { instrumentName = "Voice" midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {} \midi {}
}
"#);
    assert_eq!(piece.staves.len(), 1);
    assert_eq!(piece.voices[0].role, None);
    let codes: Vec<&str> = warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, vec!["front.layout"]);
    assert_eq!(piece.lyrics.len(), 1);
    let texts: Vec<&str> = piece.lyrics[0].syllables.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, vec!["a", "b", "c", "d"]);
}

#[test]
fn lyrics_follow_the_sung_onsets() {
    // Rests and tied continuations take no syllable, nor do notes under a slur after its first;
    // `_` takes a note without a syllable and lengthens the syllable before it.
    let piece = ok_quiet(&song(
        "mel.1 = { c'4 r4 d'4( e'4) }\nmel.2 = { f'2~ f'4 g'4 }\nmel.3 = { a'4 b'4 c''2 }",
        "verseOne = \\lyricmode { Twin -- kle star __ how \"I won\" -- der_x __ _ }",
        ONE_LINE,
    ));
    let line = &piece.lyrics[0];
    assert_eq!((line.voice, line.staff, line.verse), (0, 0, 0));
    let s = &line.syllables;
    let texts: Vec<&str> = s.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(texts, vec!["Twin", "kle", "star", "how", "I won", "der x"]);
    assert_eq!((s[0].at, s[0].last, s[0].hyphen, s[0].melisma()), (at(0, 0), at(0, 0), true, false));
    // kle on d'4( e'4): a slur melisma.
    assert_eq!((s[1].at, s[1].last), (at(0, 2), at(0, 3)));
    // star on f'2~ f'4: a tie melisma across a bar line, with an extender.
    assert_eq!((s[2].at, s[2].last, s[2].extender), (at(1, 0), at(1, 1), true));
    assert_eq!((s[3].at, s[4].at, s[4].hyphen), (at(1, 2), at(2, 0), true));
    // der_x on b'4, its `_` takes c''2.
    assert_eq!((s[5].at, s[5].last, s[5].extender, s[5].melisma()), (at(2, 1), at(2, 2), true, true));
}

#[test]
fn verses_and_counts() {
    let (piece, warnings) = ok(&song(
        "mel.1 = { c'4 d'4 e'4 f'4 }",
        "verseOne = \\lyricmode { one two three four five }\nverseTwo = \\lyricmode { a b c }",
        "    \\new Lyrics \\lyricsto \"melody\" \\verseOne\n    \\new Lyrics \\lyricsto \"melody\" \\verseTwo",
    ));
    assert_eq!(piece.lyrics.len(), 2);
    assert_eq!(piece.lyrics[0].syllables.len(), 4);
    assert_eq!((piece.lyrics[1].verse, piece.lyrics[1].syllables.len()), (1, 3));
    let codes: Vec<&str> = warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, vec!["front.lyrics_count", "front.lyrics_count"]);
}

#[test]
fn lyrics_outside_v1_are_refused() {
    let bars = "mel.1 = { c'4 d'4 e'4 f'4 }";
    let verse = "verseOne = \\lyricmode { a b c d }";
    let cases: Vec<(String, &str)> = vec![
        // Not directly after the staff that holds the voice.
        (
            format!(
                "{bars}\n{verse}\nmelody = {{ \\clef treble \\time 4/4 \\mel.1 | }}\nother = {{ \\clef bass \\time 4/4 \\low.1 | }}\nlow.1 = {{ c1 }}\n\\score {{ << \\new Staff \\with {{ instrumentName = \"V\" shortInstrumentName = \"V\" midiInstrument = \"choir aahs\" }} << \\new Voice = \"melody\" \\melody >> \\new Staff \\with {{ instrumentName = \"B\" shortInstrumentName = \"B\" midiInstrument = \"cello\" }} \\other \\new Lyrics \\lyricsto \"melody\" \\verseOne >> \\layout {{}} \\midi {{}} }}\n"
            ),
            "directly after",
        ),
        // A voice that does not exist.
        (song(bars, verse, "    \\new Lyrics \\lyricsto \"tune\" \\verseOne"), "names no voice"),
        // Inline syllables.
        (song(bars, verse, "    \\new Lyrics \\lyricsto \"melody\" { a b c d }"), "not inline"),
        // Durations on syllables.
        (song(bars, "verseOne = \\lyricmode { a4 b c d }", ONE_LINE), "duration"),
        // Commands in a verse.
        (song(bars, "verseOne = \\lyricmode { a b c d \\set stanza = \"1.\" }", ONE_LINE), "needs a nonempty syllable"),
        // Lyric ties.
        (song(bars, "verseOne = \\lyricmode { a~ c d e }", ONE_LINE), "elision joins nonempty words"),
        // \addlyrics.
        (song(bars, verse, "    \\addlyrics { a b c d }"), "own line"),
    ];
    for (src, needle) in cases {
        let e = refused(&src);
        assert_eq!(e.code, "front.lyrics", "{e}\n{src}");
        assert!(e.message.contains(needle), "{e} lacks {needle:?}");
    }
}

#[test]
fn refusals() {
    let simple = |bar: &str| one_staff(&format!("a.1 = {{ {bar} }}"), "tune", r#"\clef treble \time 4/4 \a.1 |"#);
    let cases: Vec<(String, &str, Option<&str>)> = vec![
        (
            one_staff(
                "a.1 = { c'1 }\na.2 = { d'1 }\na.3 = { e'1 }",
                "tune",
                r#"\clef treble \time 4/4 \repeat volta 2 { \a.1 | } \alternative { { \a.2 | } { \a.3 | } { \a.2 | } }"#,
            ),
            "front.alternative",
            Some("tune"),
        ),
        (
            "a.1 = { c'1 }\nb.1 = { c'1 }\na.2 = { d'1 }\nb.2 = { d'1 }\nupper = { \\clef treble \\time 4/4 \\repeat volta 2 { \\a.1 | } \\a.2 | }\nlower = { \\clef bass \\time 4/4 \\b.1 | \\b.2 | }\n\\score { << \\new Staff \\upper \\new Staff \\lower >> }".into(),
            "front.repeat",
            Some("lower"),
        ),
        (
            "d.1 = \\drummode { bd4 sn4 bd4 sn4 }\ndrumsPart = { \\d.1 | }\n\\score { \\new DrumStaff << \\new DrumVoice \\drumsPart >> }".into(),
            "front.drums",
            Some("\\new DrumStaff"),
        ),
        (simple("cqs'4 d'4 e'4 f'4"), "front.quarter_tone", Some("a.1")),
        (simple("c'4 { d'4 } e'4 f'4"), "front.text_only", Some("a.1")),
        (simple("\\override NoteHead.color = #red c'1"), "front.verbatim", Some("a.1")),
        (simple("c'4 d' e' f'"), "front.duration", Some("a.1")),
        (simple("c'2 d'4"), "front.bar_length", Some("a.1")),
        (simple("\\repeat tremolo 4 { c'16 e'16 g'16 } c'2"), "front.tremolo", Some("a.1")),
        (simple("\\repeat tremolo 2 { c'4 e'4 } c'2"), "front.tremolo", Some("a.1")),
        (simple("\\tuplet 3/2 { c'4 d'4 \\repeat tremolo 2 { e'16 f'16 } }\\p c'2"), "front.post", Some("a.1")),
        (simple("c'2-\\markup { \\small \"x\" } c'2"), "front.markup", Some("a.1")),
        (simple("\\tuplet 3/2 4 { c'8 d'8 e'8 } c'2."), "front.tuplet", Some("a.1")),
        (
            one_staff("a.1 = { c'1 }", "tune", r#"\clef treble \time 4/4 \tempo 4 = 70-60 \a.1 |"#),
            "front.tempo",
            Some("tune"),
        ),
        (
            "a.1 = { c'1 }\nb.1 = { c'1 }\nb.2 = { c'1 }\nupper = { \\a.1 | }\nlower = { \\b.1 | \\b.2 | }\n\\score { << \\new Staff \\upper \\new Staff \\lower >> }".into(),
            "front.measures",
            Some("lower"),
        ),
        (
            "a.1 = { c'1 }\ntune = { \\a.1 | }\n\\score { \\new TabStaff \\tune }".into(),
            "front.context",
            Some("\\new TabStaff"),
        ),
        (
            "a.1 = { c'1 }\ntune = { \\clef treble \\a.1 | }\n\\score { \\new Staff { \\clef bass \\tune } }".into(),
            "front.score_music",
            Some("\\score"),
        ),
        (
            "a.1 = { c'1 }\nglobalMusic = { \\time 4/4 }\ntune = { \\globalMusic \\a.1 | }\n\\score { \\new Staff \\tune }".into(),
            "front.helper",
            Some("tune"),
        ),
        (
            "a.1 = { c'1 }\ntune = \\relative c' { \\a.1 | }\n\\score { \\new Staff \\tune }".into(),
            "front.relative",
            None,
        ),
    ];
    for (body, code, at) in cases {
        let e = refused(&body);
        assert_eq!(e.code, code, "{body}\n=> {e}");
        if at.is_some() {
            assert_eq!(e.at.as_deref(), at, "{e}");
        }
        assert!(e.message.len() > 20, "{e}");
    }
}
