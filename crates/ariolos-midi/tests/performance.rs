//! Written performance: loudness curves as velocities and CC11, tempo curves as tempo events,
//! the strength options, on small fixtures (`tests/performance/`).

mod common;

use std::path::Path;

use ariolos_midi::{render_source_with, Options, Performance, Rendered};
use common::{notes, read, Ev};

type Tracks = Vec<Vec<(u64, Ev)>>;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/performance")
        .join(format!("{name}.ly"));
    std::fs::read_to_string(path).unwrap()
}

fn render_with(text: &str, perf: Performance) -> Rendered {
    let a = render_source_with(text, &Options::expressive(perf.clone())).unwrap();
    // Determinism.
    let b = render_source_with(text, &Options::expressive(perf)).unwrap();
    assert_eq!(a.midi, b.midi);
    assert_eq!(a.bar_map, b.bar_map);
    a
}

fn tracks(name: &str, perf: Performance) -> Tracks {
    read(&render_with(&fixture(name), perf).midi).1
}

/// (tick, microseconds per quarter) of the conductor track.
fn tempi(t: &Tracks) -> Vec<(u64, u32)> {
    t[0].iter()
        .filter_map(|(tick, e)| match e {
            Ev::Meta(0x51, b) => Some((
                *tick,
                (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]),
            )),
            _ => None,
        })
        .collect()
}

fn cc11(track: &[(u64, Ev)]) -> Vec<(u64, u8)> {
    track
        .iter()
        .filter_map(|(tick, e)| match e {
            Ev::Cc(_, 11, v) => Some((*tick, *v)),
            _ => None,
        })
        .collect()
}

/// CC11 in force at a note-on at `tick` (controllers at that tick come first).
fn cc_at(list: &[(u64, u8)], tick: u64) -> u8 {
    list.iter()
        .take_while(|(t, _)| *t <= tick)
        .last()
        .map_or(127, |x| x.1)
}

/// Velocity times expression at each onset of track `tr`: the loudness the note starts with.
fn onset_loudness(t: &Tracks, tr: usize) -> Vec<f64> {
    let cc = cc11(&t[tr]);
    notes(t)
        .iter()
        .filter(|n| n.0 == tr)
        .map(|n| f64::from(n.5) * f64::from(cc_at(&cc, n.3)) / 127.0)
        .collect()
}

#[test]
fn held_crescendo_rises_on_the_held_note() {
    let t = tracks("held-crescendo", Performance::default());
    let ns = notes(&t);
    assert_eq!(ns.len(), 1);
    let (_, _, _, on, off, _) = ns[0];
    let cc = cc11(&t[1]);
    let during: Vec<u8> = std::iter::once(cc_at(&cc, on))
        .chain(
            cc.iter()
                .filter(|(tick, _)| *tick > on && *tick < off)
                .map(|x| x.1),
        )
        .collect();
    assert!(during.len() > 20, "{cc:?}");
    assert!(during.windows(2).all(|w| w[0] < w[1]), "{during:?}");
    // From p relative to f up to full expression; the note starts at p.
    assert!((i32::from(during[0]) - 66).abs() <= 1, "{during:?}");
    assert!(*during.last().unwrap() >= 125);
    assert!((onset_loudness(&t, 1)[0] - 49.0).abs() <= 1.5);
    // Bounded: at most one change per 1/64 note.
    assert!(cc.len() <= 2 + 2 * 64);
}

#[test]
fn piano_plays_dynamics_by_velocity_only() {
    let t = tracks("piano-crescendo", Performance::default());
    assert!(t.iter().all(|tr| cc11(tr).is_empty()));
    let ns = notes(&t);
    assert!(ns.iter().all(|n| n.5 == 49), "{ns:?}");
    // The pedal rule: releases at a tick come before the pedal change, a press after a
    // release follows a moment later.
    let lower = &t[2];
    let at: Vec<&Ev> = lower
        .iter()
        .filter(|(k, _)| *k == 7680)
        .map(|x| &x.1)
        .collect();
    assert_eq!(at.first(), Some(&&Ev::Off(0, 48)));
    assert!(lower.contains(&(3840, Ev::Cc(0, 64, 0))));
    assert!(lower.contains(&(3880, Ev::Cc(0, 64, 127))));
}

#[test]
fn a_staff_follows_its_part_where_it_has_no_marks() {
    let t = tracks("piano-staves", Performance::default());
    let lower: Vec<u8> = notes(&t).iter().filter(|n| n.0 == 2).map(|n| n.5).collect();
    assert_eq!(lower, vec![49, 64, 95]);
    // A mark in one staff alone applies to the whole part, as for a piano.
    let upper: Vec<u8> = notes(&t).iter().filter(|n| n.0 == 1).map(|n| n.5).collect();
    assert_eq!(upper, vec![49, 64, 95]);
}

#[test]
fn hairpin_over_notes_reaches_its_target() {
    let t = tracks("hairpin-notes", Performance::default());
    let loud = onset_loudness(&t, 1);
    assert_eq!(loud.len(), 8);
    assert!(loud[..5].windows(2).all(|w| w[0] < w[1]), "{loud:?}");
    assert!((loud[0] - 49.0).abs() <= 1.0, "{loud:?}");
    assert!((loud[4] - 95.0).abs() <= 1.0, "{loud:?}");
    // The diminuendo without a target falls one step.
    assert!(loud[5..].windows(2).all(|w| w[0] > w[1]), "{loud:?}");
    assert!((loud[7] - 75.5).abs() <= 1.5, "{loud:?}");
    // Sustained sound: the expression moves inside the notes of the hairpins.
    assert!(cc11(&t[1]).len() > 8);
}

#[test]
fn fp_falls_back_and_subito_cuts_the_crescendo() {
    let t = tracks("fp-and-subito", Performance::default());
    let ns: Vec<_> = notes(&t).into_iter().filter(|n| n.0 == 1).collect();
    assert!(ns[0].5 >= 90, "{ns:?}");
    let cc = cc11(&t[1]);
    // Within a fifth of a second (192 ticks at 60) plus one grid step the note is at p.
    let settled = cc_at(&cc, 192 + 60);
    assert!((i32::from(settled) - 66).abs() <= 1, "{cc:?}");
    assert_eq!(cc_at(&cc, 3839), settled);
    let loud = onset_loudness(&t, 1);
    // c d e f under the crescendo, then g subito p.
    assert!(loud[1..5].windows(2).all(|w| w[0] < w[1]), "{loud:?}");
    assert!(loud[4] > 55.0, "{loud:?}");
    assert!((loud[5] - 49.0).abs() <= 1.0, "{loud:?}");
}

#[test]
fn rit_slows_smoothly_and_a_tempo_returns() {
    let t = tracks("rit-a-tempo", Performance::default());
    let tm = tempi(&t);
    assert_eq!(tm[0], (0, 500_000));
    let ramp: Vec<u32> = tm
        .iter()
        .filter(|(k, _)| *k >= 3840 && *k < 11520)
        .map(|x| x.1)
        .collect();
    assert!(ramp.len() >= 16 && ramp.len() <= 96, "{tm:?}");
    assert!(ramp.windows(2).all(|w| w[0] < w[1]), "{ramp:?}");
    assert!(ramp
        .windows(2)
        .all(|w| f64::from(w[1]) / f64::from(w[0]) < 1.03));
    let last = f64::from(*ramp.last().unwrap());
    assert!((last / (500_000.0 / 0.75) - 1.0).abs() < 0.02, "{last}");
    assert!(tm.contains(&(11520, 500_000)));
    assert!(!tm.iter().any(|(k, _)| *k > 0 && *k < 3840));
}

#[test]
fn accel_marked_rit_and_tempo_primo() {
    let t = tracks("accel-and-marked-rit", Performance::default());
    let tm = tempi(&t);
    let span = |a: u64, b: u64| -> Vec<u32> {
        tm.iter()
            .filter(|(k, _)| *k >= a && *k < b)
            .map(|x| x.1)
            .collect()
    };
    let accel = span(3840, 11520);
    assert!(accel.windows(2).all(|w| w[0] > w[1]), "{accel:?}");
    let end = f64::from(*accel.last().unwrap());
    assert!((end / (750_000.0 / 1.2) - 1.0).abs() < 0.02, "{end}");
    assert!(tm.contains(&(11520, 500_000)));
    // `poco rit.` with 4 = 90: reached by the end of the second measure.
    let rit = span(15360, 23040);
    assert!(rit.windows(2).all(|w| w[0] < w[1]), "{rit:?}");
    let end = f64::from(*rit.last().unwrap());
    assert!((end / 666_666.0 - 1.0).abs() < 0.03, "{end}");
    assert!(tm.contains(&(23040, 750_000)));
}

#[test]
fn fermatas_hold_by_their_strength() {
    let secs = |perf: Performance| {
        let r = render_with(&fixture("fermata"), perf);
        let bars = r.bar_map["bars"].as_array().unwrap().clone();
        let len = |i: usize| {
            bars[i]["end_seconds"].as_f64().unwrap() - bars[i]["seconds"].as_f64().unwrap()
        };
        (len(0), len(2))
    };
    // The middle one 1.75 times as long, the final one twice (both capped).
    let (a, b) = secs(Performance::default());
    assert!((a - 5.5).abs() < 0.01 && (b - 8.0).abs() < 0.01, "{a} {b}");
    let (a, b) = secs(Performance {
        fermatas: 0.0,
        ..Performance::default()
    });
    assert!((a - 4.0).abs() < 0.01 && (b - 4.0).abs() < 0.01, "{a} {b}");
    let (a, _) = secs(Performance {
        fermatas: 2.0,
        ..Performance::default()
    });
    assert!((a - 7.0).abs() < 0.01, "{a}");
}

#[test]
fn text_spans_shape_dynamics_and_tempo() {
    let t = tracks("text-spans", Performance::default());
    // `cresc. - - -` from p on the held note up to the f where the span ends.
    let loud = onset_loudness(&t, 1);
    assert!((loud[0] - 49.0).abs() <= 1.0, "{loud:?}");
    assert!(loud[1] > 60.0 && loud[1] < 95.0, "{loud:?}");
    assert!((loud[2] - 95.0).abs() <= 1.0, "{loud:?}");
    let cc = cc11(&t[1]);
    let rising: Vec<u8> = cc.iter().filter(|x| x.0 < 3840).map(|x| x.1).collect();
    assert!(
        rising.len() > 20 && rising.windows(2).all(|w| w[0] < w[1]),
        "{cc:?}"
    );
    // `rit. - - -` from bar 3 to where the span ends (bar 5), held there, then a tempo.
    let tm = tempi(&t);
    let ramp: Vec<u32> = tm
        .iter()
        .filter(|(k, _)| *k >= 7680 && *k <= 15360)
        .map(|x| x.1)
        .collect();
    assert!(
        ramp.len() >= 16 && ramp.windows(2).all(|w| w[0] < w[1]),
        "{tm:?}"
    );
    assert!(tm.contains(&(15360, 666_667)), "{tm:?}");
    assert!(!tm.iter().any(|(k, _)| *k > 15360 && *k < 19200), "{tm:?}");
    assert!(tm.contains(&(19200, 500_000)), "{tm:?}");
    assert!(!tm.iter().any(|(k, _)| *k > 0 && *k < 7680), "{tm:?}");
}

#[test]
fn slurred_hairpin_strikes_each_note_near_its_own_level() {
    let t = tracks("legato-hairpin", Performance::default());
    let ns: Vec<_> = notes(&t).into_iter().filter(|n| n.0 == 1).collect();
    let vel: Vec<u8> = ns.iter().map(|n| n.5).collect();
    // Not struck at the phrase's loudest level and attenuated: each note's velocity is near
    // the loudness its own length reaches, rising through the crescendo.
    assert!(vel[..8].windows(2).all(|w| w[0] < w[1]), "{vel:?}");
    assert!(vel[0] < 60, "{vel:?}");
    let loud = onset_loudness(&t, 1);
    assert!(loud[..8].windows(2).all(|w| w[0] < w[1]), "{loud:?}");
    assert!(
        (loud[0] - 49.0).abs() <= 1.0 && (loud[8] - 95.0).abs() <= 1.0,
        "{loud:?}"
    );
    // The steady second bar plays by velocity alone, at full expression.
    let cc = cc11(&t[1]);
    assert!(
        cc.iter().filter(|x| x.0 >= 3840).all(|x| x.1 == 127),
        "{cc:?}"
    );
    assert!(vel[8..].iter().all(|v| *v == 95), "{vel:?}");
}

#[test]
fn rolls_and_trills_follow_the_hairpin() {
    let t = tracks("roll-crescendo", Performance::default());
    let ns: Vec<_> = notes(&t).into_iter().filter(|n| n.0 == 1).collect();
    let roll: Vec<u8> = ns.iter().filter(|n| n.3 < 3840).map(|n| n.5).collect();
    assert!(roll.len() >= 16, "{roll:?}");
    assert!(roll.windows(2).all(|w| w[0] <= w[1]), "{roll:?}");
    assert!(roll[0] <= 53 && *roll.last().unwrap() >= 90, "{roll:?}");
    // The trill's main notes fall towards p.
    let main: Vec<u8> = ns
        .iter()
        .filter(|n| n.3 >= 7680 && n.3 < 11520 && n.2 == 60)
        .map(|n| n.5)
        .collect();
    assert!(main.len() >= 4, "{main:?}");
    assert!(main.windows(2).all(|w| w[0] >= w[1]), "{main:?}");
    assert!(main[0] > *main.last().unwrap() + 20, "{main:?}");
}

#[test]
fn fermatas_on_rests_hold_too() {
    let r = render_with(&fixture("fermata-rests"), Performance::default());
    let bars = r.bar_map["bars"].as_array().unwrap();
    let len =
        |i: usize| bars[i]["end_seconds"].as_f64().unwrap() - bars[i]["seconds"].as_f64().unwrap();
    // Half-bar rest 2 s -> 3.5 s, full-bar rest 4 s -> 6 s (capped), the last bar as written.
    assert!((len(0) - 5.5).abs() < 0.01, "{}", len(0));
    assert!((len(1) - 6.0).abs() < 0.01, "{}", len(1));
    assert!((len(2) - 4.0).abs() < 0.01, "{}", len(2));
}

#[test]
fn strength_options_act() {
    // No range: everything at mezzo-forte.
    let flat = Performance::from_json(r#"{"dynamic_range": 0}"#).unwrap();
    let t = tracks("hairpin-notes", flat);
    assert!(onset_loudness(&t, 1)
        .iter()
        .all(|v| (v - 80.0).abs() <= 1.0));
    // Expression off, for the piece or the part: velocity carries the curve alone.
    for json in [
        r#"{"expression": false}"#,
        r#"{"parts": {"P1": {"expression": false}}}"#,
    ] {
        let t = tracks("held-crescendo", Performance::from_json(json).unwrap());
        assert!(cc11(&t[1]).is_empty());
        assert_eq!(notes(&t)[0].5, 49);
    }
    // No tempo changes from words: rit. and a tempo leave the written tempo.
    let t = tracks(
        "rit-a-tempo",
        Performance::from_json(r#"{"tempo_changes": 0}"#).unwrap(),
    );
    assert_eq!(tempi(&t), vec![(0, 500_000)]);
    // Wider range and stronger accents.
    let wide = Performance::from_json(r#"{"dynamic_range": 1.5, "accents": 2}"#).unwrap();
    let t = tracks("hairpin-notes", wide);
    let loud = onset_loudness(&t, 1);
    assert!(
        (loud[0] - 38.3).abs() <= 1.0 && (loud[4] - 103.7).abs() <= 1.0,
        "{loud:?}"
    );
    let t = tracks(
        "fp-and-subito",
        Performance::from_json(r#"{"accents": 0}"#).unwrap(),
    );
    assert_eq!(notes(&t)[0].5, 49);
}

#[test]
fn reference_reading_keeps_written_tempo_only() {
    let r = render_source_with(&fixture("rit-a-tempo"), &Options::reference()).unwrap();
    let t = read(&r.midi).1;
    assert_eq!(tempi(&t), vec![(0, 500_000)]);
    assert!(t.iter().all(|tr| cc11(tr).is_empty()));
}

fn programs(t: &Tracks) -> Vec<Option<u8>> {
    t.iter()
        .map(|tr| {
            tr.iter().find_map(|(_, e)| match e {
                Ev::Program(_, p) => Some(*p),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn an_ensemble_keeps_its_notes_and_follows_the_rules() {
    let text = fixture("ensemble");
    let r = render_with(&text, Performance::default());
    let t = read(&r.midi).1;
    // `notes` fails on stuck or overlapping notes.
    let ns = notes(&t);
    assert!(!ns.is_empty());
    // Same notes at the same ticks with and without the tempo curve and expression.
    let plain =
        Performance::from_json(r#"{"tempo_changes": 0, "fermatas": 0, "expression": false}"#)
            .unwrap();
    let p = read(&render_with(&text, plain).midi).1;
    let key = |n: &(usize, u8, u8, u64, u64, u8)| (n.0, n.2, n.3, n.4);
    assert_eq!(
        ns.iter().map(key).collect::<Vec<_>>(),
        notes(&p).iter().map(key).collect::<Vec<_>>()
    );
    // Voice, violin, cello, then the piano's two staves (the program is on the first).
    let progs = programs(&t);
    assert_eq!(
        progs,
        vec![None, Some(52), Some(40), Some(42), Some(0), None]
    );
    for (i, tr) in t.iter().enumerate().skip(1) {
        let cc = cc11(tr);
        // The piano never gets expression; the sustained sounds do.
        assert_eq!(cc.is_empty(), i >= 4, "track {i}");
        assert!(cc.iter().all(|x| (1..=127).contains(&x.1)));
    }
    // The curve has more tempo events than the plain reading's single one, all in range.
    let tm = tempi(&t);
    assert_eq!(tempi(&p).len(), 1);
    assert!(tm.len() > 1 && tm.len() < 2000, "{}", tm.len());
    assert!(tm.iter().all(|x| x.1 >= 100_000 && x.1 <= 6_000_000));
    // Ten bars play: the repeat's two bars twice, each ending once, four more.
    assert_eq!(r.bar_map["bars"].as_array().unwrap().len(), 10);
}
