//! Native MIDI import: Standard MIDI File to the importer's intermediate and, through the
//! shared builder, strict barwise LilyPond at sounding pitch, without MuseScore.
//!
//! Pipeline: `container` and `smf` (S0) -> `events` (S1) -> `parts` (S2) ->
//! `situation` (S3) -> `tempo` (S4) -> `meter` (S5) -> `key` (S6) -> `ornament` (S7) ->
//! `quantize` (S8) -> `staff` (S9) -> `voices` (S10) -> `spell` (S11) -> `notate` (S12), with
//! `drums` (S13) and `text` (S14) alongside, `emit` (S15) building the `PartData` the shared
//! `read::build_result` turns into the score. `grid` is the integer division arithmetic of S3
//! and S8; `profiles` holds the fitted and learned data.
//!
//! This file runs the stages in that order ([`analyze`] up to a stage, [`read_midi`] all of
//! them), keeps what each stage decided for the report and `emit` ([`Run`]), applies the
//! limits that no stage owns (measures, note heads), and writes the `midi`
//! object ([`midi_json`]) and the `--explain` text ([`explain_text`]).
//!
//! Glue between the stages, decided here:
//!
//! - **Drum lengths** (S13): in a `click` or `free` file the notes of a percussion part that is
//!   not exact last until the next onset of their drum voice, at most a beat
//!   (`drums::lengths`), before S7 and S8; exact streams keep the file's lengths. Drum notes
//!   take their drum token after S9 (an unmapped key is written `sn`, `percussion_unmapped`)
//!   and their drum voice ([`drum_voices`]).
//! - **Bars** cover the notes: when quantized ends reach past S5's last bar, bars of the last
//!   meter follow; more than [`crate::MAX_MEASURES`] is `too_large`.
//! - **Instrument choice**: the catalogue name the user chose for a part, else its
//!   suggestion; percussion is drums. S9 splits and clefs by it, and
//!   `read::choose_instruments` gets the same choice, so analyze, build and check agree.
//! - **Heads**: more than [`crate::MAX_NOTES`] written note heads is `too_large`.

mod container;
mod drums;
mod emit;
mod events;
mod grid;
mod key;
mod meter;
pub mod model;
mod notate;
mod ornament;
mod parts;
mod profiles;
mod quantize;
mod situation;
mod smf;
mod spell;
mod staff;
mod tables;
mod tempo;
mod text;
mod voices;

/// The synthetic-SMF builder of the integration tests, for unit tests inside the crate.
#[cfg(test)]
#[path = "../../tests/common/smf.rs"]
pub(crate) mod test_smf;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{json, Value};

use crate::catalogue;
use crate::failure::{catch, FailureCode, ImportFailure};
use crate::num::Q;
use crate::read::{build_result, choose_instruments, BuildOptions};
use crate::types::{HeaderInfo, PartData};
use crate::{MAX_MEASURES, MAX_NOTES};

use model::{
    Bar, Candidate, Decision, FileSituation, KeySummary, Meter, MidiPartInfo, Mode, NoteFate,
    Params, Situation, Source, SourcePart, Timing,
};

pub use container::sniff_midi;
pub use model::{Analysis, MidiImport, MidiInfo, MidiOptions, Stage};

/// Imports a MIDI file (SMF, RIFF RMID or MacBinary-wrapped SMF): the whole pipeline, under
/// [`catch`], so a bug becomes `internal` and never a panic.
pub fn read_midi(data: &[u8], opts: &MidiOptions) -> Result<MidiImport, ImportFailure> {
    catch(|| {
        let run = pipeline(data, opts, Stage::Emit)?;
        finish(run, opts)
    })
}

/// Runs the stages up to and including `upto` (at least [`Stage::Read`]) and returns what they
/// decided; `--explain` reads it.
pub fn analyze(data: &[u8], opts: &MidiOptions, upto: Stage) -> Result<Analysis, ImportFailure> {
    catch(|| {
        let run = pipeline(data, opts, upto)?;
        match upto {
            Stage::Emit => finish(run, opts).map(|m| m.analysis),
            Stage::Notation => {
                // S12 runs inside the parts of S15; its result has no record of its own
                let _ = emit::parts(&run);
                Ok(run.a)
            }
            _ => Ok(run.a),
        }
    })
}

/// What the stages decided besides [`Analysis`]: the facts `emit` and the report need.
#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub a: Analysis,
    pub params: Params,
    /// The catalogue name chosen for each part, drums for percussion.
    pub instruments: Vec<String>,
    /// Per part: percussion.
    pub percussion: Vec<bool>,
    /// S9: staves of each part and the clefs of every staff.
    pub staves: Vec<u8>,
    pub clefs: Vec<staff::StaffClefs>,
    /// S10: where voices beyond the first write rests.
    pub voice_spans: Vec<voices::VoiceSpan>,
    /// S4: `rit.` / `accel.` words, the positions of simplified tempo events, the tempo of a
    /// `free` file.
    pub tempo_words: Vec<(Q, &'static str)>,
    pub tempo_simplified: Vec<Q>,
    pub estimated_bpm: Option<u32>,
    /// S5.
    pub meter_estimated: Option<Meter>,
    pub pickup_estimated: Option<Q>,
    /// S6.
    pub score_key: Option<KeySummary>,
    pub key_estimated: Option<KeySummary>,
    /// S7: (token, position of the written note that carries it) per recognised pattern.
    pub recognised: Vec<(&'static str, Q)>,
    /// S8: swing, and the positions of the notes cut at a later onset of their key (S8 and S10).
    pub swing_micro: Option<u32>,
    pub overlaps: Vec<Q>,
    /// S10: positions of the dropped duplicates.
    pub duplicates: Vec<Q>,
    /// Positions and keys of percussion notes without a drum name.
    pub unmapped: Vec<(Q, u8)>,
    /// A name or the title was decoded as a guess.
    pub text_guessed: bool,
}

impl Run {
    fn new(a: Analysis) -> Run {
        Run {
            a,
            params: profiles::PROFILES.params,
            instruments: Vec::new(),
            percussion: Vec::new(),
            staves: Vec::new(),
            clefs: Vec::new(),
            voice_spans: Vec::new(),
            tempo_words: Vec::new(),
            tempo_simplified: Vec::new(),
            estimated_bpm: None,
            meter_estimated: None,
            pickup_estimated: None,
            score_key: None,
            key_estimated: None,
            recognised: Vec::new(),
            swing_micro: None,
            overlaps: Vec::new(),
            duplicates: Vec::new(),
            unmapped: Vec::new(),
            text_guessed: false,
        }
    }
}

/// S0 and S1: the file's notes and conductor.
fn read_source(data: &[u8]) -> Result<Source, ImportFailure> {
    let unwrapped = container::unwrap(data)?;
    events::read(&smf::read(unwrapped.smf)?)
}

/// How the file was wrapped (S0), for `--explain`.
fn wrapper_decision(data: &[u8]) -> Option<Decision> {
    let label = match container::unwrap(data).ok()?.wrapper {
        container::Wrapper::None => "smf",
        container::Wrapper::Rmid => "rmid",
        container::Wrapper::MacBinary => "macbinary",
    };
    Some(Decision {
        stage: Stage::Read,
        what: "container".to_string(),
        candidates: vec![Candidate {
            label: label.to_string(),
            score: 0,
        }],
        chosen: 0,
    })
}

fn too_large(what: &str) -> ImportFailure {
    ImportFailure::new(FailureCode::TooLarge, what)
}

fn set_fates(note_map: &mut [NoteFate], fates: &[(u32, NoteFate)]) {
    for &(id, fate) in fates {
        if let Some(f) = note_map.get_mut(id as usize) {
            *f = fate;
        }
    }
}

/// The catalogue name a part is written for (module comment).
fn chosen_instrument(sp: &SourcePart, opts: &MidiOptions) -> String {
    if sp.percussion.is_some() {
        return catalogue::DRUMS.to_string();
    }
    let suggested = if sp.suggested == catalogue::DRUMS {
        "acoustic grand"
    } else {
        sp.suggested
    };
    match opts.instruments.get(&sp.pid) {
        Some(c) if !c.is_empty() && catalogue::program_of(c).is_some() => c.clone(),
        _ => suggested.to_string(),
    }
}

/// The notes S7 and S8 read: in a `click` or `free` file the percussion parts that are not
/// exact take the drum lengths (module comment); `None` when nothing changes.
fn drum_source(a: &Analysis, sit: &Situation) -> Option<Source> {
    if sit.file == FileSituation::Grid {
        return None;
    }
    let ppq = a.source.conductor.ppq;
    let mut ends: Vec<(usize, u64)> = Vec::new();
    for p in &a.parts {
        if p.percussion.is_none() || sit.exact_parts.contains(&p.pid) {
            continue;
        }
        let keys: std::collections::BTreeSet<_> = p
            .staves
            .iter()
            .flat_map(|s| s.sources.iter().copied())
            .collect();
        let idx: Vec<usize> = (0..a.source.notes.len())
            .filter(|&i| keys.contains(&a.source.notes[i].source()))
            .collect();
        let notes: Vec<model::SrcNote> = idx.iter().map(|&i| a.source.notes[i]).collect();
        let lens = drums::lengths(&notes, ppq);
        ends.extend(idx.into_iter().zip(lens));
    }
    if ends.is_empty() {
        return None;
    }
    let mut src = a.source.clone();
    for (i, off) in ends {
        src.notes[i].off = off;
    }
    Some(src)
}

/// The bars after S8 cover every note (module comment).
fn cover(bars: &mut Vec<Bar>, end: Q) -> Result<(), ImportFailure> {
    if bars.is_empty() {
        bars.push(Bar {
            start: Q::ZERO,
            len: Q::ONE,
            time: Meter { num: 4, den: 4 },
            pickup: false,
        });
    }
    loop {
        let last = *bars.last().expect("a bar");
        let last_end = last.start + last.len;
        if last_end >= end {
            break;
        }
        if bars.len() >= MAX_MEASURES {
            return Err(too_large("too many measures"));
        }
        bars.push(Bar {
            start: last_end,
            len: last.time.bar_len(),
            time: last.time,
            pickup: false,
        });
    }
    if bars.len() > MAX_MEASURES {
        return Err(too_large("too many measures"));
    }
    Ok(())
}

/// A padded pickup (S5 iv) starts at the first written onset at the latest: in a played file
/// S5 puts its start on the nearest eighth of the first onset, and S8 may write that onset
/// earlier. The pickup then starts on the sixteenth at or before it (at the bar line: no
/// pickup), and the marks and keys at its old start move with it.
fn pull_back_pickup(timing: &mut Timing, notes: &[model::QNote], pickup: &mut Option<Q>) {
    let old = timing.origin_shift;
    let Some(first) = notes.iter().map(|x| x.on).min() else {
        return;
    };
    if old <= Q::ZERO || first >= old || timing.bars.is_empty() {
        return;
    }
    let sixteenth = Q::new(1, 16);
    let steps = (first / sixteenth)
        .numer()
        .div_euclid((first / sixteenth).denom());
    let new = (Q::int(steps) * sixteenth).max(Q::ZERO);
    let bar = &mut timing.bars[0];
    bar.len = bar.len + old - new;
    bar.start = new;
    bar.pickup = bar.len < bar.time.bar_len();
    timing.origin_shift = new;
    *pickup = bar.pickup.then_some(bar.len);
    for t in timing.tempo.iter_mut().filter(|t| t.pos == old) {
        t.pos = new;
    }
    for k in timing.keys.iter_mut().filter(|k| k.pos == old) {
        k.pos = new;
    }
}

/// The two voices of a drum staff (S13): hands up, feet down (`drums::voice`), except that a
/// note which would sound across another onset of its voice takes the other voice when that
/// one is free over its span (a snare quarter under hi-hat eighths joins the bass drum); a
/// note that still sounds across a later onset of its voice ends there. So a drum chord is
/// only ever tied as a whole: LilyPond drops the new notes of a drum chord that a partial tie
/// leads into.
fn drum_voices(notes: &mut [model::QNote], note_map: &mut [NoteFate], percussion: &[bool]) {
    let mut by_staff: BTreeMap<(u16, u8), Vec<usize>> = BTreeMap::new();
    for (i, q) in notes.iter().enumerate() {
        if percussion
            .get(usize::from(q.part))
            .copied()
            .unwrap_or(false)
            && !q.grace
        {
            by_staff.entry((q.part, q.staff)).or_default().push(i);
        }
    }
    for idx in by_staff.values_mut() {
        idx.sort_by_key(|&i| (notes[i].on, notes[i].key, i));
        // the onsets each voice is preferred for
        let mut pref_on: [Vec<Q>; 2] = [Vec::new(), Vec::new()];
        for &i in idx.iter() {
            pref_on[usize::from(drums::voice(notes[i].key) - 1)].push(notes[i].on);
        }
        let later = |v: usize, s: Q, e: Q| {
            let ons = &pref_on[v];
            let k = ons.partition_point(|&o| o <= s);
            ons.get(k).is_some_and(|&o| o < e)
        };
        let mut active: [Vec<(Q, Q)>; 2] = [Vec::new(), Vec::new()];
        for &i in idx.iter() {
            let (on, off) = (notes[i].on, notes[i].off);
            for a in active.iter_mut() {
                a.retain(|m| m.1 > on);
            }
            let busy = |v: usize, active: &[Vec<(Q, Q)>; 2]| {
                active[v].iter().any(|m| m.0 < on) || later(v, on, off)
            };
            let p = usize::from(drums::voice(notes[i].key) - 1);
            let other = 1 - p;
            let v = if busy(p, &active) && !busy(other, &active) {
                other
            } else {
                p
            };
            notes[i].voice = v as u8 + 1;
            active[v].push((on, off));
        }
        // a note sounding across a later onset of its voice ends there
        for v in 1..=2u8 {
            let mine: Vec<usize> = idx
                .iter()
                .copied()
                .filter(|&i| notes[i].voice == v)
                .collect();
            let ons: Vec<Q> = mine.iter().map(|&i| notes[i].on).collect();
            for &i in &mine {
                let k = ons.partition_point(|&o| o <= notes[i].on);
                if let Some(&next) = ons.get(k) {
                    if next < notes[i].off {
                        notes[i].off = next;
                        if let Some(&id) = notes[i].src.first() {
                            if let Some(NoteFate::Kept { off, .. }) = note_map.get_mut(id as usize)
                            {
                                *off = next;
                            }
                        }
                    }
                }
            }
        }
    }
    // grace notes of a drum staff: voice 1
    for q in notes.iter_mut() {
        if percussion
            .get(usize::from(q.part))
            .copied()
            .unwrap_or(false)
            && q.grace
        {
            q.voice = 1;
        }
    }
}

/// No two notes of one key (one drum token) sound at once in one voice: S10 ensures it for
/// pitched notes (kept here as a guard), drum voices come from the keys. A note sounding into
/// a later onset of its key in its voice ends there (`overlapping_notes`); a copy at the same
/// onset is dropped (`duplicate_notes`).
fn untangle(run: &mut Run) {
    let a = &mut run.a;
    // (part, staff, voice, key, drum token)
    type Ident = (u16, u8, u8, u8, Option<&'static str>);
    let mut groups: BTreeMap<Ident, Vec<usize>> = BTreeMap::new();
    for (i, q) in a.qnotes.iter().enumerate() {
        if q.grace {
            continue;
        }
        let ident = if q.drum.is_some() {
            (0, q.drum)
        } else {
            (q.key, None)
        };
        groups
            .entry((q.part, q.staff, q.voice, ident.0, ident.1))
            .or_default()
            .push(i);
    }
    let mut drop: Vec<bool> = vec![false; a.qnotes.len()];
    for idx in groups.values_mut() {
        idx.sort_by_key(|&i| (a.qnotes[i].on, a.qnotes[i].off, i));
        let mut prev: Option<usize> = None;
        for &i in idx.iter() {
            let Some(j) = prev else {
                prev = Some(i);
                continue;
            };
            let on = a.qnotes[i].on;
            if a.qnotes[j].on == on {
                // a copy: the longer one stays
                drop[j] = true;
                run.duplicates.push(on);
                for &id in &a.qnotes[j].src {
                    if let Some(f) = a.note_map.get_mut(id as usize) {
                        *f = NoteFate::Dropped(model::DropReason::Duplicate);
                    }
                }
            } else if a.qnotes[j].off > on {
                a.qnotes[j].off = on;
                run.overlaps.push(on);
                if let Some(&id) = a.qnotes[j].src.first() {
                    if let Some(NoteFate::Kept { off, .. }) = a.note_map.get_mut(id as usize) {
                        *off = on;
                    }
                }
            }
            prev = Some(i);
        }
    }
    if drop.iter().any(|&d| d) {
        let mut k = 0;
        a.qnotes.retain(|_| {
            let keep = !drop[k];
            k += 1;
            keep
        });
    }
}

/// The stages up to `upto` (S0-S11, and the lyric placement of S14 from `Notation` on).
fn pipeline(data: &[u8], opts: &MidiOptions, upto: Stage) -> Result<Run, ImportFailure> {
    let source = read_source(data)?;
    let mut run = Run::new(Analysis::after_read(source));
    let explain = opts.explain;
    if explain {
        run.a.decisions.extend(wrapper_decision(data));
    }
    if upto == Stage::Read {
        return Ok(run);
    }
    let prof = &profiles::PROFILES;
    let p = &prof.params;
    // S2
    parts::apply(&mut run.a, explain)?;
    if upto == Stage::Parts {
        return Ok(run);
    }
    let a = &mut run.a;
    // S3
    let (sit, d) = situation::decide(&a.source, &a.parts, p);
    if explain {
        a.decisions.push(d);
    }
    a.stage = Stage::Situation;
    a.situation = Some(sit.clone());
    if upto == Stage::Situation {
        return Ok(run);
    }
    // S4
    let t = tempo::run(&a.source, &a.parts, &sit, prof);
    let mut timing = Timing {
        axis: t.axis.clone(),
        tempo: t.tempo.clone(),
        fermatas: t.fermatas.clone(),
        ..Timing::default()
    };
    if explain {
        a.decisions.extend(t.decisions.iter().cloned());
    }
    run.tempo_words = t.words.clone();
    run.tempo_simplified = t.simplified.clone();
    run.estimated_bpm = t.estimated_bpm;
    a.stage = Stage::Tempo;
    a.timing = Some(timing.clone());
    if upto == Stage::Tempo {
        return Ok(run);
    }
    // S5
    let m = meter::run(&a.source, &a.parts, &sit, &t.axis, prof);
    tempo::finish_units(&mut timing.tempo, &m.bars);
    timing.bars = m.bars.clone();
    timing.origin_shift = m.origin_shift;
    if explain {
        a.decisions.extend(m.decisions.iter().cloned());
    }
    run.meter_estimated = m.estimated;
    run.pickup_estimated = m.pickup_estimated;
    a.stage = Stage::Meter;
    a.timing = Some(timing.clone());
    if upto == Stage::Meter {
        return Ok(run);
    }
    // S6
    let k = key::run(&a.source, &a.parts, &sit, &t.axis, &timing.bars, prof);
    timing.keys = k.keys.clone();
    if explain {
        a.decisions.extend(k.decisions.iter().cloned());
    }
    run.score_key = Some(k.score_key);
    run.key_estimated = k.estimated;
    a.stage = Stage::Key;
    a.timing = Some(timing.clone());
    if upto == Stage::Key {
        return Ok(run);
    }
    // S7 and S8 (on the drum lengths of played percussion)
    let drum_src = drum_source(a, &sit);
    let src78 = drum_src.as_ref().unwrap_or(&a.source);
    let o = ornament::run(src78, &a.parts, &sit, &timing, &a.note_map, prof);
    set_fates(&mut a.note_map, &o.fates);
    if explain {
        a.decisions.extend(o.decisions.iter().cloned());
    }
    a.stage = Stage::Ornaments;
    if upto == Stage::Ornaments {
        a.qnotes = o
            .notes
            .iter()
            .map(|x| model::QNote {
                part: x.part,
                src: x.src.clone(),
                key: x.key,
                on: x.on,
                off: x.off,
                group: 0,
                staff: x.staff,
                voice: 1,
                grace: x.grace_of.is_some(),
                ornament: x.ornament,
                staccato: false,
                spelled: None,
                drum: None,
                lyrics: Vec::new(),
                moved: false,
                completed: false,
            })
            .collect();
        return Ok(run);
    }
    let q = quantize::run(src78, &a.parts, &sit, &timing, &o, prof);
    drop(drum_src);
    set_fates(&mut a.note_map, &q.fates);
    if explain {
        a.decisions.extend(q.decisions.iter().cloned());
    }
    a.qnotes = q.qnotes;
    run.swing_micro = q.swing_micro;
    let end = a
        .qnotes
        .iter()
        .map(|x| x.off.max(x.on))
        .max()
        .unwrap_or(Q::ZERO);
    pull_back_pickup(&mut timing, &a.qnotes, &mut run.pickup_estimated);
    cover(&mut timing.bars, end)?;
    // positions of the written notes by source id, for the report
    let mut pos_of: BTreeMap<u32, Q> = BTreeMap::new();
    for x in &a.qnotes {
        for &id in &x.src {
            pos_of.entry(id).or_insert(x.on);
        }
    }
    run.recognised = o
        .recognised
        .iter()
        .map(|r| {
            let carrier = match r.kind {
                ornament::Kind::Grace => r.notes.get(1).or(r.notes.first()),
                ornament::Kind::Sign(_) => r.notes.first(),
            };
            let pos = carrier
                .and_then(|id| pos_of.get(id).copied())
                .unwrap_or_else(|| tempo::tick_position(&a.source.conductor, r.tick));
            (r.kind.token(), pos)
        })
        .collect();
    run.overlaps = q.overlaps.iter().map(|&(_, at)| at).collect();
    a.stage = Stage::Quantize;
    a.timing = Some(timing.clone());
    if upto == Stage::Quantize {
        return Ok(run);
    }
    // S9
    run.instruments = a
        .parts
        .iter()
        .map(|sp| chosen_instrument(sp, opts))
        .collect();
    run.percussion = a.parts.iter().map(|sp| sp.percussion.is_some()).collect();
    let instruments: Vec<&str> = run.instruments.iter().map(String::as_str).collect();
    let st = staff::run(
        &mut a.qnotes,
        &a.source.notes,
        &a.parts,
        &instruments,
        &timing.bars,
        p,
    );
    if explain {
        a.decisions.extend(st.decisions.iter().cloned());
    }
    a.staves_split = st.split.clone();
    run.staves = st.staves.clone();
    run.clefs = st.clefs;
    // S13: drum tokens and drum voices
    for x in a.qnotes.iter_mut() {
        if !run
            .percussion
            .get(usize::from(x.part))
            .copied()
            .unwrap_or(false)
        {
            continue;
        }
        x.drum = drums::token(x.key);
        if x.drum.is_none() {
            run.unmapped.push((x.on, x.key));
            x.drum = Some(emit::UNMAPPED_DRUM);
        }
    }
    drum_voices(&mut a.qnotes, &mut a.note_map, &run.percussion);
    a.stage = Stage::Staves;
    if upto == Stage::Staves {
        return Ok(run);
    }
    // S10
    let v = voices::run(
        &mut a.qnotes,
        &mut a.note_map,
        &timing.bars,
        &run.percussion,
        p,
    );
    if explain {
        a.decisions.extend(v.decisions.iter().cloned());
    }
    let mut pos_now: BTreeMap<u32, Q> = BTreeMap::new();
    for x in &a.qnotes {
        if let Some(&id) = x.src.first() {
            pos_now.entry(id).or_insert(x.on);
        }
    }
    run.overlaps
        .extend(v.cut.iter().filter_map(|id| pos_now.get(id).copied()));
    run.duplicates = v
        .dropped
        .iter()
        .filter_map(|id| pos_of.get(id).copied())
        .collect();
    run.voice_spans = v.spans;
    untangle(&mut run);
    let a = &mut run.a;
    a.stage = Stage::Voices;
    if upto == Stage::Voices {
        return Ok(run);
    }
    // S11
    let mut file_staff: Vec<u16> = Vec::with_capacity(a.parts.len());
    let mut n = 0u16;
    for sp in &a.parts {
        file_staff.push(n);
        n = n.saturating_add(sp.staves.len().max(1) as u16);
    }
    let staves_in: Vec<u16> = a
        .parts
        .iter()
        .map(|sp| sp.staves.len().max(1) as u16)
        .collect();
    let staff_index = |part: u16, staff: u8| -> u16 {
        let pi = usize::from(part);
        let first = file_staff.get(pi).copied().unwrap_or(0);
        let within = u16::from(staff.max(1)).min(staves_in.get(pi).copied().unwrap_or(1));
        first + within - 1
    };
    spell::spell(&mut a.qnotes, &timing.keys, &staff_index, p);
    a.stage = Stage::Spelling;
    if upto == Stage::Spelling {
        return Ok(run);
    }
    a.stage = Stage::Notation;
    Ok(run)
}

/// S14 placement, S12 and S15: the builder's parts, the report, `read::build_result`.
fn finish(mut run: Run, opts: &MidiOptions) -> Result<MidiImport, ImportFailure> {
    let lyrics = emit::place_lyrics(&mut run.a);
    let built = emit::parts(&run);
    if built.heads > MAX_NOTES {
        return Err(too_large("too many notes"));
    }
    let header = text::header(&run.a.source, opts.default_title.as_deref());
    run.text_guessed = header.guessed || text::names(&run.a.source).guessed;
    let report = emit::report(&run, &lyrics);
    let suggested: BTreeMap<String, &'static str> = run
        .a
        .parts
        .iter()
        .map(|sp| (sp.pid.clone(), sp.suggested))
        .collect();
    let mut parts: Vec<PartData> = built.parts;
    let suggest = |pd: &PartData| suggested.get(&pd.pid).copied().unwrap_or("acoustic grand");
    choose_instruments(&mut parts, &opts.instruments, &suggest);
    let head = HeaderInfo {
        title: header.title.clone(),
        creators: Vec::new(),
        rights: header.copyright.clone(),
    };
    let build = BuildOptions {
        source_label: "MIDI".to_string(),
        staff_changes: false,
    };
    let result = build_result(parts, Vec::new(), report, head, None, &build)?;
    let midi = midi_info(&run, header.ariolos_marker);
    run.a.stage = Stage::Emit;
    Ok(MidiImport {
        result,
        midi,
        analysis: run.a,
    })
}

/// Quarter notes per minute of a tempo mark, rounded.
fn mark_qpm(mark: &model::TempoMark) -> u32 {
    let (base, dots) = mark.unit;
    let p = 1i128 << u32::from(dots).min(16);
    let len = base * Q::new(2 * p - 1, p);
    let qpm = Q::int(i128::from(mark.per_minute)) * len * Q::int(4);
    let r = (qpm + Q::new(1, 2))
        .numer()
        .div_euclid((qpm + Q::new(1, 2)).denom());
    u32::try_from(r.max(1)).unwrap_or(u32::MAX)
}

/// The `midi` object.
fn midi_info(run: &Run, ariolos_marker: bool) -> MidiInfo {
    let a = &run.a;
    let c = &a.source.conductor;
    let file = a.situation.as_ref().map_or(FileSituation::Grid, |s| s.file);
    let exact: &[String] = a.situation.as_ref().map_or(&[], |s| &s.exact_parts);
    let parts = a
        .parts
        .iter()
        .map(|p| {
            let ex = file == FileSituation::Grid || exact.contains(&p.pid);
            MidiPartInfo {
                id: p.pid.clone(),
                situation: if ex { FileSituation::Grid } else { file },
                exact: ex,
            }
        })
        .collect();
    let timing = a.timing.as_ref();
    let tempo_bpm = timing
        .and_then(|t| t.tempo.first())
        .map(|t| mark_qpm(&t.mark))
        .unwrap_or_else(|| tempo::qpm(u64::from(tempo::DEFAULT_US_PER_QUARTER)));
    let meter = timing
        .and_then(|t| t.bars.first())
        .map_or(Meter { num: 4, den: 4 }, |b| b.time);
    let key = run.score_key.unwrap_or(KeySummary {
        fifths: 0,
        mode: Mode::Major,
    });
    MidiInfo {
        format: c.format,
        ppq: c.ppq,
        situation: file,
        parts,
        tempo_bpm,
        meter,
        key,
        ariolos_marker,
    }
}

/// The `midi` object of the CLI output as JSON: `{format, ppq, situation,
/// parts: [{id, situation, exact}], tempo_bpm, meter, key: {fifths, mode}, ariolos_marker}`.
pub fn midi_json(m: &MidiInfo) -> Value {
    let parts: Vec<Value> = m
        .parts
        .iter()
        .map(|p| json!({"id": p.id, "situation": p.situation.label(), "exact": p.exact}))
        .collect();
    let mode = match m.key.mode {
        Mode::Major => "major",
        Mode::Minor => "minor",
    };
    json!({
        "format": m.format,
        "ppq": m.ppq,
        "situation": m.situation.label(),
        "parts": parts,
        "tempo_bpm": m.tempo_bpm,
        "meter": m.meter.to_string(),
        "key": {"fifths": m.key.fifths, "mode": mode},
        "ariolos_marker": m.ariolos_marker,
    })
}

/// The `--explain` text: one line per decision with its candidates' scores, the chosen one
/// marked; then what became of the notes. For debugging only.
pub fn explain_text(a: &Analysis) -> String {
    let mut out = String::new();
    for d in &a.decisions {
        let _ = write!(out, "{} {}:", d.stage.label(), d.what);
        for (i, c) in d.candidates.iter().enumerate() {
            let mark = if i == d.chosen { "*" } else { "" };
            let _ = write!(out, " {}{mark}={}", c.label, c.score);
        }
        out.push('\n');
    }
    let mut fates: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &a.note_map {
        let k = match f {
            NoteFate::Pending => "pending",
            NoteFate::Kept { .. } => "kept",
            NoteFate::Absorbed { .. } => "absorbed",
            NoteFate::Dropped(_) => "dropped",
        };
        *fates.entry(k).or_default() += 1;
    }
    let _ = write!(out, "notes:");
    for (k, n) in fates {
        let _ = write!(out, " {k}={n}");
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::test_smf::{Smf, Track};
    use super::*;

    fn import(bytes: &[u8]) -> MidiImport {
        read_midi(bytes, &MidiOptions::default()).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn bytes_that_are_no_midi_file_are_an_error_not_a_panic() {
        let opts = MidiOptions::default();
        assert!(read_midi(b"", &opts).is_err());
        assert!(read_midi(b"<score-partwise/>", &opts).is_err());
        assert!(analyze(b"", &opts, Stage::Read).is_err());
    }

    #[test]
    fn the_test_builder_is_reachable_from_unit_tests() {
        let bytes = Smf::format0(480)
            .track(Track::new().note(0, 480, 0, 60, 90))
            .bytes();
        assert_eq!(&bytes[..4], b"MThd");
    }

    #[test]
    fn a_scale_imports_exactly() {
        let mut t = Track::new()
            .bpm(0, 100)
            .time_sig(0, 4, 4)
            .key_sig(0, 0, false);
        for (i, k) in [60u8, 62, 64, 65, 67, 69, 71, 72].iter().enumerate() {
            t = t.note(i as u64 * 480, 480, 0, *k, 80);
        }
        let m = import(&Smf::format0(480).track(t).bytes());
        let text = &m.result.text;
        assert!(text.contains("c'4 d'4 e'4 f'4"), "{text}");
        assert!(text.contains("g'4 a'4 b'4 c''4"), "{text}");
        assert!(text.contains("\\tempo 4 = 100"), "{text}");
        assert!(m.result.report.is_empty(), "{:?}", m.result.report);
        assert_eq!(m.midi.situation, FileSituation::Grid);
        assert_eq!(m.midi.tempo_bpm, 100);
        assert_eq!(m.analysis.stage, Stage::Emit);
        assert!(m
            .analysis
            .note_map
            .iter()
            .all(|f| matches!(f, NoteFate::Kept { .. })));
    }

    #[test]
    fn a_padded_pickup_starts_the_score_at_its_first_note() {
        // a DAW's first bar: three quarters of silence, then a quarter pickup, two bars
        let mut t = Track::new()
            .bpm(0, 100)
            .time_sig(0, 4, 4)
            .key_sig(0, 0, false);
        t = t.note(3 * 480, 480, 0, 67, 80);
        for (i, k) in [72u8, 71, 69, 67, 65, 64, 62, 60].iter().enumerate() {
            t = t.note(1920 + i as u64 * 480, 480, 0, *k, 80);
        }
        let m = import(&Smf::format0(480).track(t).bytes());
        let text = &m.result.text;
        assert!(text.contains("\\partial 4"), "{text}");
        assert!(text.contains("\\tempo 4 = 100 g'4 }"), "{text}");
        assert!(text.contains("c''4 b'4 a'4 g'4"), "{text}");
        // the score starts at the pickup: the first note sounds at 0, the bars follow it
        let first = &m.result.source_notes[0].1[0];
        assert_eq!((first.on, first.key), (Q::ZERO, 67));
        assert_eq!(
            m.analysis.timing.as_ref().unwrap().origin_shift,
            Q::new(3, 4)
        );
        assert!(m.result.report.iter().any(|e| e.code == "pickup_estimated"));
    }

    #[test]
    fn every_stage_can_be_the_last() {
        let t = Track::new()
            .time_sig(0, 3, 4)
            .note(0, 480, 0, 60, 80)
            .note(480, 960, 0, 64, 80);
        let bytes = Smf::format0(480).track(t).bytes();
        for stage in Stage::ALL {
            let a = analyze(&bytes, &MidiOptions::default(), stage).unwrap();
            assert_eq!(a.stage, stage, "{stage:?}");
        }
    }

    #[test]
    fn the_midi_object_and_explain_text() {
        let mut t = Track::new()
            .bpm(0, 90)
            .time_sig(0, 6, 8)
            .key_sig(0, -3, true);
        for i in 0..24u64 {
            t = t.note(i * 240, 240, 0, [60, 63, 67][(i % 3) as usize], 80);
        }
        let bytes = Smf::format0(480).track(t).bytes();
        let opts = MidiOptions {
            explain: true,
            ..MidiOptions::default()
        };
        let m = read_midi(&bytes, &opts).unwrap();
        let j = midi_json(&m.midi);
        assert_eq!(j["meter"], "6/8");
        assert_eq!(j["key"]["fifths"], -3);
        assert_eq!(j["key"]["mode"], "minor");
        assert_eq!(j["situation"], "grid");
        assert_eq!(j["tempo_bpm"], 90);
        assert_eq!(j["parts"][0]["id"], "P1");
        let e = explain_text(&m.analysis);
        assert!(e.contains("s1 container: smf*=0"), "{e}");
        assert!(e.contains("s3 situation: grid*="), "{e}");
        assert!(e.contains("notes: kept=24"), "{e}");
        // without --explain no decisions are kept
        let plain = import(&bytes);
        assert!(plain.analysis.decisions.is_empty());
        assert_eq!(plain.result, m.result);
    }
}
