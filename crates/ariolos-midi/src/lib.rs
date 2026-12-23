//! Playback MIDI from the Ariolos score model: a Standard MIDI File (format 1) and the bar map
//! the playback cursor needs, both from the same interpretation and measure grid the MusicXML
//! export writes (`ariolos_musicxml::interpret_source`), so measures and ticks agree with it.
//!
//! Layout: track 0 holds tempo and time signatures; then one track per staff in score order,
//! named after its part. A part plays on one channel (drums on channel 10; pizz. notes of bowed
//! strings on a second one); its first staff track carries the program, its last one the
//! sustain pedal (CC64), so every note release of the part precedes a pedal change at the same
//! tick. Repeats play out as LilyPond's
//! `\unfoldRepeats` plays them. Output is deterministic.
//!
//! Written performance in two layers: the musical layer turns the score into neutral loudness
//! (`dynamics.rs`) and tempo (`tempo.rs`) curves, the output layer maps them to General MIDI
//! (velocities, CC11 on held notes of sustained sounds in `expression.rs`, tempo events).
//! [`Performance`] sets how strongly they act.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};

use ariolos_musicxml::measures::{self, Measure};
use ariolos_musicxml::playback::{self, DRUM_CHANNEL, MELODIC};
use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{Anchor, DirKind, Pedal, PedalAction, PedalMark, Timeline};
use ariolos_musicxml::{ExportError, Interpreted};
use serde_json::{json, Value};

mod dynamics;
mod expression;
mod options;
mod perform;
mod smf;
mod technique;
mod tempo;
mod unfold;
mod words;

pub use options::{PartStrength, Performance, Strength, MAX_OPTIONS_BYTES};

pub use ariolos_musicxml::SourceError;

type R<T> = Result<T, ExportError>;

/// Ticks per quarter note.
pub const PPQ: u16 = 960;
/// Version of the bar map payload.
pub const BAR_MAP_VERSION: u32 = 1;
/// Each channel's controllers at the start, so a synthesizer plays alike whatever it played
/// before:
/// - a controller reset (CC121), because the performance writes expression, pedals and
///   pitch bends and must not start from values left behind;
/// - the settings a controller reset need not restore: channel volume (CC7) and pan (CC10)
///   at the General MIDI defaults, 100 and centre, and the reverb (CC91) and chorus (CC93)
///   sends at none, so the file asks for no effect on top of the sounds.
const CHANNEL_SETUP: [(u8, u8); 5] = [(121, 0), (7, 100), (10, 64), (91, 0), (93, 0)];
/// The pitch-bend sensitivity of a melodic channel, which a controller reset need not
/// restore either: registered parameter 0 selected (CC101, CC100), set to
/// [`perform::BEND_RANGE`] semitones and no cents (CC6, CC38) for the glissandi, then no
/// parameter selected, so a later data entry changes nothing.
const BEND_SETUP: [(u8, u8); 6] = [
    (101, 0),
    (100, 0),
    (6, perform::BEND_RANGE as u8),
    (38, 0),
    (101, 127),
    (100, 127),
];
/// The controllers a channel starts with, in writing order.
fn channel_setup(bends: bool) -> impl Iterator<Item = (u8, u8)> {
    let bend: &[(u8, u8)] = if bends { &BEND_SETUP } else { &[] };
    CHANNEL_SETUP.into_iter().chain(bend.iter().copied())
}

/// Pitch bends a glissando writes every this many ticks.
const BEND_STEP: u64 = PPQ as u64 / 48;
/// Most pitch-bend events of one performance.
const MAX_BENDS: usize = 200_000;

/// How the score is played.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Articulation lengths, slurs, ornaments, tremolo strokes, grace notes, rit./accel.,
    /// fermatas, expression and the pedal change delay. `false` gives the plain reference
    /// reading, comparable with LilyPond's MIDI: written lengths, no grace notes, written tempo
    /// marks only (two-note tremolos still alternate, as `\unfoldRepeats` writes them out).
    pub expressive: bool,
    /// Strength of the written performance (expressive reading only).
    pub performance: Performance,
    /// Slurred notes overlap the next slightly. Off for MuseScore General, where an overlap
    /// sounds like a new attack; kept for sample libraries that connect overlapping notes.
    pub legato_overlap: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            expressive: true,
            performance: Performance::default(),
            legato_overlap: false,
        }
    }
}

impl Options {
    /// The expressive reading with these strengths.
    pub fn expressive(performance: Performance) -> Options {
        Options {
            performance,
            ..Options::default()
        }
    }

    /// The plain reference reading.
    pub fn reference() -> Options {
        Options {
            expressive: false,
            ..Options::default()
        }
    }
}

pub struct Rendered {
    pub midi: Vec<u8>,
    pub bar_map: Value,
}

/// LilyPond source to playback MIDI and bar map.
pub fn render_source(text: &str) -> Result<Rendered, SourceError> {
    render_source_with(text, &Options::default())
}

pub fn render_source_with(text: &str, opts: &Options) -> Result<Rendered, SourceError> {
    // As LilyPond: the first score with a `\midi` block plays, else the engraved one.
    let it = ariolos_musicxml::interpret_source_midi(text, false)?;
    if it.timeline.unfolded {
        // `\unfolded` music is played but not printed: the notes come from the playback
        // interpretation, the bar map keeps the printed measures.
        let played = ariolos_musicxml::interpret_source_midi(text, true)?;
        return render(&played, Some(&it), opts).map_err(SourceError::Export);
    }
    render(&it, None, opts).map_err(SourceError::Export)
}

/// `{"midi": "<base64>", "bar_map": {...}}`, the `--json` answer of `ariolos score midi`.
pub fn envelope(r: &Rendered) -> String {
    json!({"midi": base64(&r.midi), "bar_map": r.bar_map}).to_string()
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= c.len() {
                s.push(T[((n >> shift) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Whole notes to ticks, rounded half up.
fn ticks(q: Q) -> R<u64> {
    let scaled = q.mul(Q::int(4 * i64::from(PPQ)))?;
    let (n, d) = (scaled.num(), scaled.den());
    let t = (2 * n + d).div_euclid(2 * d);
    u64::try_from(t)
        .ok()
        .filter(|t| *t <= smf::MAX_TICK)
        .ok_or_else(|| ExportError::limit("the performance is too long"))
}

fn quarters(q: Q) -> f64 {
    q.num() as f64 / q.den() as f64 * 4.0
}

struct PartPlan {
    channel: u8,
    port: u8,
    program: u8,
    name: String,
    instrument: Option<String>,
    /// Track index of each staff of the part, in order.
    tracks: Vec<usize>,
    /// Channel of its pizz. notes on bowed strings (on the part's port).
    pizz: Option<u8>,
}

fn plan_parts(
    tl: &Timeline,
    technique: Option<&technique::Technique>,
) -> (Vec<PartPlan>, HashMap<usize, usize>) {
    let mut plans = Vec::new();
    let mut staff_track = HashMap::new();
    let mut next_track = 1;
    // Channels, ports and programs as the MusicXML's part list states them.
    let routes = playback::routes(tl);
    let mut taken: Vec<(u8, u8)> = routes.iter().map(|r| (r.port, r.channel)).collect();
    for (i, (part, route)) in tl.parts.iter().zip(&routes).enumerate() {
        let mut tracks = Vec::new();
        for &s in &part.staves {
            staff_track.insert(s, next_track);
            tracks.push(next_track);
            next_track += 1;
        }
        let name = part
            .name
            .clone()
            .or_else(|| part.midi.clone())
            .unwrap_or_else(|| format!("Part {}", i + 1));
        plans.push(PartPlan {
            channel: route.channel,
            port: route.port,
            program: route.program,
            name,
            instrument: part.midi.clone(),
            tracks,
            pizz: None,
        });
    }
    // pizz. channels after all parts, so the parts keep theirs: a free channel on the part's
    // port, else one another part plays pizz. on there (the same sound). Without either the
    // part plays its pizz. notes on its own channel.
    for (i, part) in tl.parts.iter().enumerate() {
        let gm = |m: Option<&str>| {
            m.and_then(ariolos_musicxml::gm_program)
                .map(|p| (p - 1) as u8)
        };
        let bowed = std::iter::once(gm(part.midi.as_deref()))
            .chain(part.changes.iter().map(|c| gm(c.midi.as_deref())))
            .any(|p| technique::bowed(p.unwrap_or(0)));
        let plays = technique.is_some_and(|t| t.any_pizz(tl, i));
        if plans[i].channel == DRUM_CHANNEL || !bowed || !plays {
            continue;
        }
        let port = plans[i].port;
        let free = MELODIC
            .iter()
            .copied()
            .find(|c| !taken.contains(&(port, *c)));
        let shared = || plans.iter().filter(|p| p.port == port).find_map(|p| p.pizz);
        plans[i].pizz = free.or_else(shared);
        if let Some(c) = free {
            taken.push((port, c));
        }
    }
    (plans, staff_track)
}

fn time_sig(num: u32, den: u32) -> Option<smf::Body> {
    if !(1..=255).contains(&num) || !den.is_power_of_two() || den > 64 {
        return None;
    }
    let clocks = (96 / den).max(1) as u8;
    Some(smf::Body::TimeSig(
        num as u8,
        den.trailing_zeros() as u8,
        clocks,
    ))
}

/// Pedals and their controllers: sustain, sostenuto, una corda.
const PEDALS: [(Pedal, u8); 3] = [
    (Pedal::Sustain, 64),
    (Pedal::Sostenuto, 66),
    (Pedal::UnaCorda, 67),
];

/// One pedal of each part in score time: (moment, down), in order.
fn pedals(tl: &Timeline, pedal: Pedal) -> Vec<Vec<(Q, bool)>> {
    let mut out: Vec<Vec<(Q, usize, bool)>> = vec![Vec::new(); tl.parts.len()];
    let mut order = 0;
    // A change mark lifts and presses again.
    let mut add = |part: usize, t: Q, m: &PedalMark, out: &mut Vec<Vec<(Q, usize, bool)>>| {
        if m.pedal != pedal {
            return;
        }
        if m.action != PedalAction::Down {
            order += 1;
            out[part].push((t, order, false));
        }
        if m.action != PedalAction::Up {
            order += 1;
            out[part].push((t, order, true));
        }
    };
    for v in &tl.voices {
        for e in &v.events {
            for d in e.dirs.iter().chain(e.dirs_after.iter()) {
                if let DirKind::Pedal(m) = &d.kind {
                    add(tl.staves[e.staff].part, e.onset, m, &mut out);
                }
            }
        }
    }
    for (p, part) in tl.parts.iter().enumerate() {
        let mut dirs: Vec<_> = part.dirs.iter().collect();
        dirs.sort_by_key(|d| d.seq);
        for d in dirs {
            if let DirKind::Pedal(m) = &d.dir.kind {
                let Anchor::Time { at, .. } = d.anchor;
                add(p, at, m, &mut out);
            }
        }
    }
    out.into_iter()
        .map(|mut l| {
            // At one moment a release comes before a new press.
            l.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)).then(a.1.cmp(&b.1)));
            l.into_iter().map(|(t, _, d)| (t, d)).collect()
        })
        .collect()
}

/// The music ends with the last event of a voice that sounds (the voices the MusicXML
/// writes): spacer lines without notes, dissolved by the preparation, fill no measure.
fn sounding_end(tl: &Timeline) -> R<Q> {
    Ok(tl
        .voices
        .iter()
        .flat_map(|v| v.events.iter())
        .map(|e| e.onset.add(e.dur))
        .collect::<R<Vec<Q>>>()?
        .into_iter()
        .fold(Q::ZERO, Q::max))
}

/// The printed measure of each measure of a playback interpretation: times after
/// `\unfolded` music move back by its length; a measure inside it has none (the bar map keeps
/// the measure played before it).
fn printed_measures(
    played: &[Measure],
    unprinted: &[(Q, Q)],
    printed: &[Measure],
) -> R<Vec<Option<usize>>> {
    let mut out = Vec::with_capacity(played.len());
    for m in played {
        let mut shift = Q::ZERO;
        let mut inside = false;
        for &(a, b) in unprinted {
            if b <= m.start {
                shift = shift.add(b.sub(a)?)?;
            } else {
                inside = a <= m.start;
                break;
            }
        }
        out.push((!inside).then_some(measures::find(printed, m.start.sub(shift)?)));
    }
    Ok(out)
}

/// Renders `it`; `printed`: the printed interpretation when `it` is the playback one.
fn render(it: &Interpreted, printed: Option<&Interpreted>, opts: &Options) -> R<Rendered> {
    let tl = &it.timeline;
    let ms = &it.measures;
    let music_end = sounding_end(tl)?;
    let spans = unfold::spans(tl, music_end)?;
    let perf_end = spans
        .last()
        .map_or(Ok(Q::ZERO), |s| s.at.add(s.to.sub(s.from)?))?;
    let end_tick = ticks(perf_end)?;
    let strengths: Vec<Strength> = (0..tl.parts.len())
        .map(|p| opts.performance.part(p))
        .collect();
    let folded = tempo::folded(
        tl,
        ms,
        tempo::midi_block_tempo(&it.score),
        opts.expressive,
        &opts.performance,
    )?;
    let curves = dynamics::curves(tl, &strengths, &folded);
    let technique = opts.expressive.then(|| technique::Technique::new(tl));
    let (plans, staff_track) = plan_parts(tl, technique.as_ref());
    let channels: Vec<(u8, u8)> = plans.iter().map(|p| (p.port, p.channel)).collect();
    let routing = perform::Routing {
        channels: &channels,
        technique: technique.as_ref(),
    };
    let mut notes = perform::notes(tl, &spans, &curves, &folded, opts, &strengths, &routing)?;
    let track_count = 1 + staff_track.len();
    let mut tracks: Vec<smf::Track> = (0..track_count).map(|_| smf::Track::default()).collect();
    let use_ports = plans.iter().any(|p| p.port > 0);
    let part_of_track: HashMap<usize, usize> = plans
        .iter()
        .enumerate()
        .flat_map(|(p, plan)| plan.tracks.iter().map(move |t| (*t, p)))
        .collect();

    // Conductor: tempo and time signatures.
    let tempo_map = tempo::performed(&folded, &spans)?;
    let mut tempo_ticks: Vec<(u64, u32)> = Vec::new();
    for (at, us) in &tempo_map {
        let t = ticks(*at)?;
        match tempo_ticks.last_mut() {
            Some(last) if last.0 == t => last.1 = *us,
            _ => tempo_ticks.push((t, *us)),
        }
    }
    for (t, us) in &tempo_ticks {
        tracks[0].push(*t, smf::Body::Tempo(*us));
    }
    let mut last_sig: Option<(u32, u32)> = None;
    for s in &spans {
        let mut points: Vec<(Q, (u32, u32))> = Vec::new();
        let first = measures::find(ms, s.from);
        let sig = ms[first].sig_at(s.from);
        points.push((s.from, (sig.num, sig.den)));
        for m in &ms[first..] {
            if m.start >= s.to {
                break;
            }
            if m.start > s.from {
                points.push((m.start, (m.time.num, m.time.den)));
            }
            for (t, sig) in &m.mid_times {
                if *t > s.from && *t < s.to {
                    points.push((*t, (sig.num, sig.den)));
                }
            }
        }
        for (t, sig) in points {
            if last_sig == Some(sig) {
                continue;
            }
            last_sig = Some(sig);
            if let Some(body) = time_sig(sig.0, sig.1) {
                tracks[0].push(ticks(s.at.add(t.sub(s.from)?)?)?, body);
            }
        }
    }

    // Track heads: names, port, program, key signatures.
    for (p, plan) in plans.iter().enumerate() {
        for (k, &tr) in plan.tracks.iter().enumerate() {
            let t = &mut tracks[tr];
            t.push(0, smf::Body::TrackName(plan.name.clone()));
            if let Some(inst) = &plan.instrument {
                t.push(0, smf::Body::InstrumentName(inst.clone()));
            }
            if use_ports {
                t.push(0, smf::Body::Port(plan.port));
            }
            if k == 0 {
                t.push(0, smf::Body::Program(plan.channel, plan.program));
                // Drums do not bend.
                let bends = plan.channel != DRUM_CHANNEL;
                for (c, v) in channel_setup(bends) {
                    t.push(0, smf::Body::Control(plan.channel, c, v));
                }
                if let Some(ch) = plan.pizz.filter(|ch| *ch != plan.channel) {
                    t.push(0, smf::Body::Program(ch, technique::PIZZICATO));
                    for (c, v) in channel_setup(true) {
                        t.push(0, smf::Body::Control(ch, c, v));
                    }
                }
            }
        }
        for &s in &tl.parts[p].staves {
            if tl.staves[s].drum || plan.channel == DRUM_CHANNEL {
                continue;
            }
            let tr = staff_track[&s];
            let mut keys = tl.staves[s].keys.clone();
            keys.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            // The sounding key, as LilyPond writes it: a transposing staff's written key moved
            // by its `\transposition` in force (fifths `7 * chromatic - 12 * diatonic`).
            let transpositions = &tl.staves[s].transpositions;
            let sounding = |t: Q, mut key: ariolos_musicxml::timeline::Key| {
                let tr = transpositions
                    .iter()
                    .filter(|x| x.0 <= t)
                    .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
                    .map(|x| x.2);
                if let Some(tr) = tr {
                    key.fifths += 7 * tr.chromatic - 12 * tr.diatonic;
                }
                key
            };
            let key_at = |t: Q| {
                keys.iter()
                    .rev()
                    .find(|k| k.0 <= t)
                    .map(|k| sounding(t, k.2))
            };
            let mut last = None;
            for sp in &spans {
                let mut points = vec![(sp.from, key_at(sp.from))];
                for k in &keys {
                    if k.0 > sp.from && k.0 < sp.to {
                        points.push((k.0, Some(sounding(k.0, k.2))));
                    }
                }
                for (t, key) in points {
                    let Some(key) = key else { continue };
                    let sig = (key.fifths, key.mode == "minor");
                    if last == Some(sig) || !(-7..=7).contains(&key.fifths) {
                        continue;
                    }
                    last = Some(sig);
                    tracks[tr].push(
                        ticks(sp.at.add(t.sub(sp.from)?)?)?,
                        smf::Body::KeySig(sig.0 as i8, sig.1),
                    );
                }
            }
        }
        // Instrument changes (`\set Staff.midiInstrument` in the music): the program in force
        // at each played moment, on the part's channel in its first track.
        let part = &tl.parts[p];
        let changing = !part.changes.is_empty() && plan.channel != DRUM_CHANNEL;
        if let Some(&tr) = plan.tracks.first().filter(|_| changing) {
            let program_at = |t: Q| {
                part.midi_at(t)
                    .and_then(ariolos_musicxml::gm_program)
                    .map_or(0, |g| (g - 1) as u8)
            };
            let mut last = plan.program;
            for sp in &spans {
                let inside = part
                    .changes
                    .iter()
                    .map(|c| c.at)
                    .filter(|t| *t > sp.from && *t < sp.to);
                for t in std::iter::once(sp.from).chain(inside) {
                    let program = program_at(t);
                    if program == last {
                        continue;
                    }
                    last = program;
                    tracks[tr].push(
                        ticks(sp.at.add(t.sub(sp.from)?)?)?,
                        smf::Body::Program(plan.channel, program),
                    );
                }
            }
        }
    }

    // Expression (CC11) on held notes of sustained sounds, in the part's first track.
    if opts.expressive {
        let mut budget = expression::MAX_EVENTS;
        for (p, plan) in plans.iter().enumerate() {
            let (Some(&tr), Some(&first)) = (plan.tracks.first(), tl.parts[p].staves.first())
            else {
                continue;
            };
            if plan.channel == DRUM_CHANNEL
                || !expression::sustained(plan.program)
                || !strengths[p].expression
            {
                continue;
            }
            // pizz. notes sound on another channel, by velocity alone.
            let mut own: Vec<&mut perform::PNote> = notes
                .iter_mut()
                .filter(|n| tl.staves[n.staff].part == p && !(n.pizz && plan.pizz.is_some()))
                .collect();
            if own.is_empty() {
                continue;
            }
            let points = expression::realize(&mut own, &curves[first], &spans, &mut budget)?;
            // Full expression from the start, unless the first change is at the start.
            if points.first().is_none_or(|p| !p.0.is_zero()) {
                tracks[tr].push(0, smf::Body::Control(plan.channel, 11, 127));
            }
            for (at, v) in points {
                tracks[tr].push(ticks(at)?, smf::Body::Control(plan.channel, 11, v));
            }
        }
    }

    // Glissandi by pitch bend, in the note's track: from the note's start to the
    // target, held, and back to the centre when the note ends.
    let mut bends = 0usize;
    for n in &notes {
        let Some((semis, reach)) = n.bend else {
            continue;
        };
        let Some(&tr) = staff_track.get(&n.staff) else {
            continue;
        };
        let plan = &plans[part_of_track[&tr]];
        let (on, end, off) = (ticks(n.on)?, ticks(reach)?, ticks(n.off)?);
        let end = end.clamp(on + 1, off.max(on + 1));
        let full = f64::from(semis) * 8192.0 / f64::from(perform::BEND_RANGE);
        let mut t = on;
        while t < end && bends < MAX_BENDS {
            let v = full * (t - on) as f64 / (end - on) as f64;
            tracks[tr].push(t, smf::Body::PitchBend(plan.channel, v.round() as i16));
            bends += 1;
            t += BEND_STEP;
        }
        tracks[tr].push(end, smf::Body::PitchBend(plan.channel, full.round() as i16));
        tracks[tr].push(off.max(end), smf::Body::PitchBend(plan.channel, 0));
        bends += 2;
    }

    // Notes, one sounding note per key and channel at a time.
    // (port, channel, key) -> (on, off, velocity, track)
    type Played = Vec<(u64, u64, u8, usize)>;
    let mut by_key: BTreeMap<(u8, u8, u8), Played> = BTreeMap::new();
    for n in &notes {
        let Some(&tr) = staff_track.get(&n.staff) else {
            continue;
        };
        let plan = &plans[part_of_track[&tr]];
        let on = ticks(n.on)?;
        let off = ticks(n.off)?.max(on + 1);
        let channel = match plan.pizz {
            Some(ch) if n.pizz => ch,
            _ => plan.channel,
        };
        by_key
            .entry((plan.port, channel, n.pitch))
            .or_default()
            .push((on, off, n.velocity, tr));
    }
    for ((_, channel, pitch), mut list) in by_key {
        list.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(a.3.cmp(&b.3)));
        let mut merged: Vec<(u64, u64, u8, usize)> = Vec::with_capacity(list.len());
        for n in list {
            match merged.last_mut() {
                // A unison struck together sounds once, as long and loud as its longest part.
                Some(m) if m.0 == n.0 => {
                    m.1 = m.1.max(n.1);
                    m.2 = m.2.max(n.2);
                }
                // A note struck again while it sounds ends there; the key sounds on as long
                // as the longer of the two (as in LilyPond's MIDI).
                Some(m) if n.0 < m.1 => {
                    let held = m.1;
                    m.1 = n.0;
                    merged.push((n.0, n.1.max(held), n.2, n.3));
                }
                _ => merged.push(n),
            }
        }
        // A key struck again from another staff's track: release it one tick early, so the
        // release cannot follow the new note-on when a player merges the tracks.
        for i in 1..merged.len() {
            let (next_on, next_track) = (merged[i].0, merged[i].3);
            let m = &mut merged[i - 1];
            if m.1 == next_on && m.3 != next_track && m.1 > m.0 + 1 {
                m.1 -= 1;
            }
        }
        for (on, off, v, tr) in merged {
            tracks[tr].push(on, smf::Body::NoteOn(channel, pitch, v));
            tracks[tr].push(off, smf::Body::NoteOff(channel, pitch));
        }
    }

    // Pedals, in the part's last staff track.
    for (pedal, control) in PEDALS {
        for (p, list) in pedals(tl, pedal).into_iter().enumerate() {
            let plan = &plans[p];
            let Some(&tr) = plan.tracks.last() else {
                continue;
            };
            let mut performed: Vec<(u64, bool)> = Vec::new();
            let mut down = false;
            let set = |tick: u64, d: bool, performed: &mut Vec<(u64, bool)>, down: &mut bool| {
                if *down != d {
                    performed.push((tick, d));
                    *down = d;
                }
            };
            for s in &spans {
                let before = list
                    .iter()
                    .take_while(|(t, _)| *t < s.from)
                    .last()
                    .is_some_and(|(_, d)| *d);
                set(ticks(s.at)?, before, &mut performed, &mut down);
                for (t, d) in list.iter().filter(|(t, _)| *t >= s.from && *t < s.to) {
                    let tick = ticks(s.at.add(t.sub(s.from)?)?)?;
                    if *d && down && performed.last().is_some_and(|x| x.0 == tick && x.1) {
                        continue;
                    }
                    if *d && down {
                        // A press while down is a pedal change: release, then press again.
                        performed.push((tick, false));
                        down = false;
                    }
                    set(tick, *d, &mut performed, &mut down);
                }
            }
            set(end_tick, false, &mut performed, &mut down);
            let delay = if opts.expressive && pedal != Pedal::UnaCorda {
                u64::from(PPQ / 24)
            } else {
                0
            };
            for i in 0..performed.len() {
                let (tick, d) = performed[i];
                let mut at = tick;
                // A press right after a release goes down a moment later (legato pedalling), so
                // notes released at that tick in any track are not caught by it.
                if d && delay > 0 && i > 0 && performed[i - 1] == (tick, false) {
                    let next = performed.get(i + 1).map_or(u64::MAX, |x| x.0);
                    at = (tick + delay)
                        .min(tick + next.saturating_sub(tick) / 2)
                        .max(tick);
                }
                tracks[tr].push(
                    at,
                    smf::Body::Control(plan.channel, control, if d { 127 } else { 0 }),
                );
            }
        }
    }

    for t in &mut tracks {
        t.end = end_tick;
    }
    let midi = smf::write(PPQ, tracks)?;
    let clock = tempo::Clock::new(&tempo_ticks, PPQ);
    let grid = match printed {
        Some(p) => Grid {
            measures: &p.measures,
            end: sounding_end(&p.timeline)?,
            of_played: printed_measures(ms, &tl.unprinted, &p.measures)?,
        },
        None => Grid {
            measures: ms,
            end: music_end,
            of_played: (0..ms.len()).map(Some).collect(),
        },
    };
    let unfolded = !tl.unprinted.is_empty()
        || spans.len() != 1
        || spans.first().is_some_and(|s| !s.from.is_zero());
    let mut bar_map = bar_map(ms, &grid, &spans, unfolded, perf_end, &clock)?;
    // A `\midi`-only score plays: its bars are not the engraved score's.
    if tl.other_score {
        bar_map["midi_score"] = json!(true);
    }
    // Manual repeat bar lines repeat here; LilyPond's MIDI plays them once.
    if !tl.manual_repeats.is_empty() {
        bar_map["manual_repeats"] = json!(true);
    }
    Ok(Rendered { midi, bar_map })
}

/// The printed measures the bar map lists, where their music ends, and the printed measure of
/// each played one.
struct Grid<'a> {
    measures: &'a [Measure],
    end: Q,
    of_played: Vec<Option<usize>>,
}

fn bar_map(
    ms: &[Measure],
    grid: &Grid,
    spans: &[unfold::Span],
    unfolded: bool,
    end: Q,
    clock: &tempo::Clock,
) -> R<Value> {
    let score_end = grid.end;
    // A last measure the music does not fill ends with the music, as in the MusicXML.
    let measures: Vec<Value> = grid
        .measures
        .iter()
        .map(|m| {
            json!({
                "n": m.number,
                "start": quarters(m.start.min(score_end)),
                "end": quarters(m.end.min(score_end)),
                "implicit": m.implicit,
                "time": format!("{}/{}", m.time.num, m.time.den),
            })
        })
        .collect();
    let mut bars: Vec<Value> = Vec::new();
    let mut last: Option<usize> = None;
    for s in spans {
        let first = measures::find(ms, s.from);
        for (k, m) in ms.iter().enumerate().skip(first) {
            if m.start >= s.to {
                break;
            }
            let a = m.start.max(s.from);
            let b = m.end.min(s.to);
            if b <= a {
                continue;
            }
            let start = s.at.add(a.sub(s.from)?)?;
            let stop = s.at.add(b.sub(s.from)?)?;
            let (t0, t1) = (ticks(start)?, ticks(stop)?);
            let k = match grid.of_played.get(k).copied().flatten() {
                Some(p) => p,
                None => last.unwrap_or(0),
            };
            last = Some(k);
            let n = grid.measures.get(k).map_or(m.number, |p| p.number);
            bars.push(json!({
                "measure": k,
                "n": n,
                "start": quarters(start),
                "end": quarters(stop),
                "tick": t0,
                "end_tick": t1,
                "seconds": clock.seconds(t0),
                "end_seconds": clock.seconds(t1),
            }));
        }
    }
    let end_tick = ticks(end)?;
    Ok(json!({
        "v": BAR_MAP_VERSION,
        "ppq": PPQ,
        "unfolded": unfolded,
        "duration_ticks": end_tick,
        "duration_seconds": clock.seconds(end_tick),
        "measures": measures,
        "bars": bars,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn ticks_round_half_up() {
        assert_eq!(ticks(Q::new(1, 4).unwrap()).unwrap(), 960);
        assert_eq!(ticks(Q::new(1, 12).unwrap()).unwrap(), 320);
        assert_eq!(ticks(Q::new(1, 7680).unwrap()).unwrap(), 1);
        assert!(ticks(Q::int(1_000_000)).is_err());
    }
}
