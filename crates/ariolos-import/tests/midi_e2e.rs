//! End-to-end tests of the MIDI import: the reference round trip of the fixture sources, the
//! round trip of LilyPond's MIDI of the same sources with the note check, determinism and
//! option invariance, the small MIDI fixtures, and the part and lyric limits.

mod common;

use std::time::{Duration, Instant};

use ariolos_import::check::{self, merge_ties};
use ariolos_import::{
    analyze, read_midi, FailureCode, ImportResult, MidiImport, MidiOptions, Stage, Q,
};
use ariolos_score::parse;

use common::smf::{Smf, Track};
use common::*;

fn import(data: &[u8], opts: &MidiOptions) -> MidiImport {
    read_midi(data, opts).unwrap_or_else(|e| panic!("import failed: {e}"))
}

/// (key, onset, length) of the import's sounding notes: ties merged, graces out, sorted.
fn import_notes(res: &ImportResult) -> Vec<(i64, Q, Q)> {
    let mut out: Vec<(i64, Q, Q)> = res
        .source_notes
        .iter()
        .flat_map(|(_, ns)| merge_ties(ns))
        .filter(|n| !n.grace)
        .map(|n| (n.key, n.on, n.dur.unwrap_or(Q::ZERO)))
        .collect();
    out.sort();
    out
}

/// The notes of a file against its import: every note of the file is in the import with its
/// key, its onset (within two ticks) and its length (within two ticks, or completed by the
/// gate repair or a staccato); the notes left out are the ones the analysis accounts for
/// (ornaments, dropped duplicates and zero-length notes); the import has no note the file
/// lacks.
fn same_notes(midi: &[u8], m: &MidiImport) -> Result<(), String> {
    let (ppq, tracks) = check::read_midi_tracks(midi).map_err(|e| e.to_string())?;
    let q = 4 * i128::from(ppq.max(1));
    let tol = Q::new(2, q);
    let origin = Q::new(i128::from(m.analysis.source.conductor.origin), q);
    let mut file: Vec<(i64, Q, Q)> = tracks
        .iter()
        .flat_map(|(_, ns)| ns.iter())
        .map(|&(on, key, dur)| {
            (
                key,
                Q::new(i128::from(on), q) - origin,
                Q::new(i128::from(dur), q),
            )
        })
        .collect();
    file.sort();
    let import = import_notes(&m.result);
    let completed: Vec<(i64, Q)> = m
        .analysis
        .qnotes
        .iter()
        .filter(|x| x.completed)
        .map(|x| (i64::from(x.key), x.on))
        .collect();
    let close = |a: Q, b: Q| (a - b) <= tol && (b - a) <= tol;
    let mut used = vec![false; import.len()];
    let mut unmatched = 0usize;
    let mut problems: Vec<String> = Vec::new();
    for &(key, on, dur) in &file {
        let from = import.partition_point(|x| (x.0, x.1) < (key, on - tol));
        let found = (from..import.len())
            .take_while(|&i| import[i].0 == key && import[i].1 <= on + tol)
            .find(|&i| !used[i]);
        match found {
            Some(i) => {
                used[i] = true;
                let (_, ion, idur) = import[i];
                if !close(idur, dur) && !completed.contains(&(key, ion)) {
                    problems.push(format!("{key}@{ion}: length {idur}, the file {dur}"));
                }
            }
            None => unmatched += 1,
        }
    }
    for (i, n) in import.iter().enumerate() {
        if !used[i] {
            problems.push(format!("{}@{}: not in the file", n.0, n.1));
        }
    }
    let accounted = m
        .analysis
        .note_map
        .iter()
        .filter(|f| {
            matches!(
                f,
                ariolos_import::midi::model::NoteFate::Absorbed { .. }
                    | ariolos_import::midi::model::NoteFate::Dropped(_)
            )
        })
        .count();
    if unmatched != accounted {
        problems.push(format!(
            "{unmatched} file notes not in the import, {accounted} accounted for"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        problems.truncate(4);
        Err(problems.join("; "))
    }
}

#[test]
fn reference_round_trip_gives_the_notes_back() {
    // the reference writer plays the written notes on the exact grid
    let mut failed = Vec::new();
    for name in sources::names() {
        let midi = reference_midi(&sources::source(&name));
        let m = match read_midi(&midi, &MidiOptions::default()) {
            Ok(m) => m,
            Err(e) => {
                failed.push(format!("{name}: {e}"));
                continue;
            }
        };
        assert_eq!(parse(&m.result.text).unwrap(), m.result.score, "{name}");
        if let Err(e) = same_notes(&midi, &m) {
            failed.push(format!("{name}: {e}"));
        }
        // a clean grid file: no estimate of the time axis
        for code in ["tempo_estimated", "quantized"] {
            if m.result.report.iter().any(|e| e.code == code) {
                failed.push(format!("{name}: {code} on a reference file"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn lilypond_round_trip_passes_the_note_check() {
    // LilyPond's MIDI of a source, imported; the import's text plays the notes of that file
    let mut failed = Vec::new();
    for name in sources::names() {
        let m = match read_midi(&sources::lilypond_midi(&name), &MidiOptions::default()) {
            Ok(m) => m,
            Err(e) => {
                failed.push(format!("{name}: {e}"));
                continue;
            }
        };
        let chk = verify(&m.result);
        if !chk.ok || chk.notes == 0 {
            failed.push(format!(
                "{name}: {:?}",
                &chk.details[..chk.details.len().min(3)]
            ));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn the_same_bytes_give_the_same_output_and_choices_keep_the_parts() {
    let midi = reference_midi(&sources::source("grandstaff"));
    let opts = MidiOptions::default();
    let a = import(&midi, &opts);
    let b = import(&midi, &opts);
    let json = |m: &MidiImport| ariolos_import::output::result_json(&m.result, true, None);
    assert_eq!(json(&a), json(&b));
    assert_eq!(a.midi, b.midi);
    // analyze and import agree on the parts
    let an = analyze(&midi, &opts, Stage::Parts).unwrap();
    let ids: Vec<String> = a.result.parts.iter().map(|p| p.id.clone()).collect();
    let an_ids: Vec<String> = an.parts.iter().map(|p| p.pid.clone()).collect();
    assert_eq!(ids, an_ids);
    // any instrument choice keeps ids and order
    for instrument in ["violin", "acoustic grand", "flute", "not an instrument"] {
        let mut o = MidiOptions::default();
        for id in &ids {
            o.instruments.insert(id.clone(), instrument.to_string());
        }
        let c = import(&midi, &o);
        let got: Vec<String> = c.result.parts.iter().map(|p| p.id.clone()).collect();
        assert_eq!(got, ids, "{instrument}");
        let notes = |m: &MidiImport| import_notes(&m.result);
        assert_eq!(notes(&c), notes(&a), "{instrument}");
    }
}

#[test]
fn the_midi_fixtures_import() {
    let opts = MidiOptions::default();
    // a named clarinet track in 2/4 and B flat major
    let m = import(&fixture("named_track.mid"), &opts);
    let parts: Vec<(&str, i64)> = m
        .result
        .parts
        .iter()
        .map(|p| (p.instrument.as_str(), p.staves))
        .collect();
    assert_eq!(parts, [("clarinet", 1)]);
    assert_eq!(m.midi.meter.to_string(), "2/4");
    assert_eq!(m.midi.key.fifths, -2);
    assert_eq!(m.result.stats.bars, 7);
    // a played piano waltz in one track: one part on two staves, 3/4
    let m = import(&fixture("piano_waltz.mid"), &opts);
    let parts: Vec<(&str, i64)> = m
        .result
        .parts
        .iter()
        .map(|p| (p.instrument.as_str(), p.staves))
        .collect();
    assert_eq!(parts, [("acoustic grand", 2)]);
    assert_eq!(m.midi.meter.to_string(), "3/4");
    assert!(
        m.result.text.contains("\\new PianoStaff"),
        "{}",
        m.result.text
    );
    assert!(m.result.report.iter().any(|e| e.code == "staves_split"));
    // flute, cello and drums with a meter change
    let m = import(&fixture("trio_meter_change.mid"), &opts);
    let parts: Vec<(&str, bool)> = m
        .result
        .parts
        .iter()
        .map(|p| (p.instrument.as_str(), p.percussion))
        .collect();
    assert_eq!(parts, [("flute", false), ("cello", false), ("drums", true)]);
    assert!(m.result.text.contains("\\drummode"), "{}", m.result.text);
    assert_eq!(parse(&m.result.text).unwrap(), m.result.score);
}

#[test]
fn sixty_five_parts_are_too_large() {
    let mut smf = Smf::format1(480);
    for i in 0..65u64 {
        let ch = (i % 15) as u8;
        let ch = if ch >= 9 { ch + 1 } else { ch };
        smf = smf.track(
            Track::new()
                .port(0, (i / 15) as u8)
                .name(0, &format!("Part {i}"))
                .note(0, 480, ch, 60, 80),
        );
    }
    let err = read_midi(&smf.bytes(), &MidiOptions::default()).unwrap_err();
    assert_eq!(err.code, FailureCode::TooLarge, "{err}");
}

#[test]
fn a_hundred_thousand_lyrics_stay_bounded() {
    let mut t = Track::new().time_sig(0, 4, 4);
    for i in 0..256u64 {
        t = t.note(i * 480, 480, 0, 60 + (i % 12) as u8, 80);
    }
    for i in 0..100_000u64 {
        t = t.lyric((i % 256) * 480, "la");
    }
    let bytes = Smf::format0(480).track(t).bytes();
    let t0 = Instant::now();
    let m = import(&bytes, &MidiOptions::default());
    assert!(t0.elapsed() < Duration::from_secs(20), "{:?}", t0.elapsed());
    // at most 8 verses; the rest is reported
    assert!(!m.result.text.contains("Nine"));
    let verses = m.result.text.matches("\\lyricsto").count();
    assert!(verses <= 8, "{verses}");
    let entry = m
        .result
        .report
        .iter()
        .find(|e| e.code == "midi_not_imported")
        .expect("the dropped verses are reported");
    assert!(
        entry.details.iter().any(|d| d == "verses_beyond_limit"),
        "{entry:?}"
    );
}

#[test]
fn lyrics_on_notes_and_markers() {
    let t = Track::new()
        .time_sig(0, 4, 4)
        .marker(0, "A")
        .note(0, 480, 0, 60, 80)
        .lyric(0, "Hal-")
        .note(480, 480, 0, 62, 80)
        .lyric(480, "lo")
        .note(960, 960, 0, 64, 80)
        .lyric(960, "world");
    let m = import(&Smf::format0(480).track(t).bytes(), &MidiOptions::default());
    let text = &m.result.text;
    assert!(text.contains("\\lyricsto"), "{text}");
    assert!(text.contains("Hal"), "{text}");
    // a marker is a section label (strict notation writes `\mark` only as `\mark \default`)
    assert!(text.contains("\\sectionLabel \"A\""), "{text}");
}
