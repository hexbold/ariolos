//! S1, notes and conductor: FIFO pairing per (port, channel, key), merged tempo and
//! time-signature events, per-track key events, texts, programs, the controller summary and
//! the origin check.
//!
//! Input: the tracks of `smf`. Output: [`super::model::Source`].
//!
//! Decisions of this stage (everything else is the plain reading of the records):
//!
//! - **Pairing.** One FIFO per (port, channel, key) and track: a note-off ends the oldest open
//!   note of its key, note-ons at one tick are separate notes, a note-off without an open note
//!   is ignored, a note without a note-off ends at its track's last event tick. At 128 open
//!   notes of one key the oldest is closed at the new onset (counted as damaged data). Note ids
//!   are dense in the order of the note-on events (track by track). Zero-length notes stay in
//!   [`Source::notes`]: whether one is dropped (pitched) or lengthened (drums) depends on the
//!   part, which S2 decides.
//! - **Conductor.** Tempo and time-signature events of all tracks, stable by tick, track and
//!   position; the last of several at one tick is the only one kept. Key events stay per track,
//!   texts keep their order within a tick. A text is scoped by the port and the channel prefix
//!   (cleared by the next channel event) in effect on its track; a prefix above 15 is none.
//! - **Format 2.** The first pattern only; the others are counted ([`IgnoredKind::FurtherPatterns`]).
//!   A format number above 2 is read as format 1.
//! - **SMPTE division.** Ticks are converted to a nominal 120 per quarter at 120 per minute
//!   (240 per second, rounded), the file's tempo events are dropped and one tempo event of
//!   500000 at tick 0 stands for them; [`Conductor::smpte`] is set. 29 frames per second is 29.97.
//! - **Counts** ([`Conductor::ignored`], sorted by kind, no zero entries; `emit` decides what
//!   the report makes of them): `SustainPedal` and `Sostenuto` the CC64 and CC66 events;
//!   `PitchBend` the bends away from the centre; `ChannelPressure` and `PolyPressure` the
//!   events; `ControllerCurves` the changes of value of CC2, CC7 and CC11 per channel (the
//!   first value is a setting); `ProgramChanges` the changes to another program after the
//!   channel's first note; `Sysex` the messages other than the GM/GS/XG resets and the GS
//!   rhythm message, which are used or harmless; `FurtherPatterns` the format-2 patterns with
//!   notes after the first; `FurtherTracks` the `MTrk` chunks beyond the limit;
//!   `DamagedData` the tracks cut short plus the open notes closed by the 128 limit. The kinds
//!   later stages fill (`VelocityChanges`, `ChordPlayback`, `LyricsWithoutNotes`,
//!   `VersesBeyondLimit`) are not set here.
//! - **Controller summary** ([`Controllers`]): sustain-pedal intervals (down at 64 or more,
//!   closed at the end of the file when left open), pitch-bend counts and MPE master channels,
//!   all in global time order over all tracks.
//! - **Rhythm channels**: a bank MSB 120 (GM2) or 127/126 (XG) selected before the channel's
//!   first note, and the last GS "use for rhythm part" message (a reset message clears the
//!   earlier ones).
//! - **Origin check.** LilyPond shifts a piece that starts with grace notes: every note of the
//!   piece moves by the grace length t0 and the time-signature event is written again there.
//!   The origin is t0 when the first conductor event after tick 0 lies before one quarter and
//!   repeats the value in effect at tick 0 (time signature or tempo), at least one note starts
//!   before t0 and all of those end by t0, and a note starts at t0. Otherwise 0.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::model::{
    ChannelCount, Conductor, Controllers, IgnoredKind, KeyEvent, Meter, PedalSpan, ProgramEvent,
    RhythmChannel, RhythmSource, Source, SrcNote, TempoEvent, TextEvent, TimeEvent,
};
use super::smf::{Division, Msg, Smf, Sysex};
use crate::failure::ImportFailure;
use crate::MIDI_MAX_OPEN_NOTES;

/// Ticks per quarter of a file with an SMPTE division, after conversion.
pub(super) const NOMINAL_PPQ: u32 = 120;
/// The tempo of such a file: 120 per minute.
const NOMINAL_US_PER_QUARTER: u32 = 500_000;
/// The centre of the pitch-bend wheel.
const BEND_CENTRE: u16 = 8192;

/// Maps file ticks to the nominal ticks of [`Conductor::ppq`].
struct Clock {
    num: u128,
    den: u128,
}

impl Clock {
    fn identity() -> Clock {
        Clock { num: 1, den: 1 }
    }

    /// `fps` frames per second (29 is 29.97) and `ticks_per_frame` subframes: 240 nominal ticks
    /// per second.
    fn smpte(fps: u8, ticks_per_frame: u8) -> Clock {
        let (frames, per) = if fps == 29 {
            (30_000u128, 1001u128)
        } else {
            (u128::from(fps), 1)
        };
        Clock {
            num: 240 * per,
            den: frames * u128::from(ticks_per_frame),
        }
    }

    /// Rounded half up.
    fn map(&self, tick: u64) -> u64 {
        if self.num == self.den {
            return tick;
        }
        ((u128::from(tick) * self.num * 2 + self.den) / (2 * self.den)) as u64
    }
}

/// A channel-state event, kept for the pass in global time order.
struct Rec {
    tick: u64,
    track: u16,
    port: u8,
    ch: u8,
    what: What,
}

enum What {
    /// The channel's first note-on.
    FirstNote,
    BankMsb(u8),
    BankLsb(u8),
    Program(u8),
    Pedal(bool),
    /// CC 101 and 100: the registered parameter number.
    RpnMsb(u8),
    RpnLsb(u8),
    /// CC 98 and 99: a non-registered parameter selected, so CC 6 is not for RPN 6.
    Nrpn,
    /// CC 6, the data entry.
    DataEntry(u8),
    /// The GS rhythm-part message (value 0 = off).
    GsRhythm(u8),
    /// A GM/GS/XG reset.
    Reset,
}

/// What the tracks add up to before the global pass.
#[derive(Default)]
struct Acc {
    notes: Vec<SrcNote>,
    tempo: Vec<(u64, u32)>,
    time: Vec<(u64, Meter)>,
    keys: Vec<KeyEvent>,
    texts: Vec<TextEvent>,
    recs: Vec<Rec>,
    first_on: BTreeSet<(u8, u8)>,
    bends: BTreeMap<(u8, u8), u32>,
    ignored: BTreeMap<IgnoredKind, u32>,
    /// The last tick of any track.
    last_tick: u64,
}

impl Acc {
    fn bump(&mut self, kind: IgnoredKind) {
        let n = self.ignored.entry(kind).or_insert(0);
        *n = n.saturating_add(1);
    }

    fn add(&mut self, kind: IgnoredKind, count: u32) {
        if count > 0 {
            let n = self.ignored.entry(kind).or_insert(0);
            *n = n.saturating_add(count);
        }
    }
}

fn pack(port: u8, ch: u8, key: u8) -> u32 {
    (u32::from(port) << 16) | (u32::from(ch) << 8) | u32::from(key)
}

/// Pairs notes and gathers the conductor and the controller summary of `smf`.
pub(super) fn read(smf: &Smf) -> Result<Source, ImportFailure> {
    let (ppq, smpte, clock) = match smf.division {
        Division::Ppq(p) => (u32::from(p), false, Clock::identity()),
        Division::Smpte {
            fps,
            ticks_per_frame,
        } => (NOMINAL_PPQ, true, Clock::smpte(fps, ticks_per_frame)),
    };
    let format = if smf.format <= 2 { smf.format } else { 1 };
    let mut acc = Acc::default();

    let read_tracks = if format == 2 {
        smf.tracks.len().min(1)
    } else {
        smf.tracks.len()
    };
    if format == 2 {
        let patterns = smf
            .tracks
            .iter()
            .skip(1)
            .filter(|t| t.events.iter().any(|e| matches!(e.msg, Msg::NoteOn { .. })))
            .count();
        acc.add(
            IgnoredKind::FurtherPatterns,
            u32::try_from(patterns).unwrap_or(u32::MAX),
        );
    }
    acc.add(IgnoredKind::FurtherTracks, smf.further_tracks);

    for (index, track) in smf.tracks.iter().take(read_tracks).enumerate() {
        let track_no = index as u16;
        let end = clock.map(track.end_tick);
        acc.last_tick = acc.last_tick.max(end);
        if track.damaged {
            acc.bump(IgnoredKind::DamagedData);
        }
        let mut port = 0u8;
        let mut prefix: Option<u8> = None;
        let mut open: BTreeMap<u32, VecDeque<u32>> = BTreeMap::new();
        let mut last_cc: BTreeMap<(u8, u8, u8), u8> = BTreeMap::new();
        for event in &track.events {
            let tick = clock.map(event.tick);
            match &event.msg {
                Msg::NoteOn { ch, key, vel } => {
                    prefix = None;
                    let id = acc.notes.len() as u32;
                    acc.notes.push(SrcNote {
                        id,
                        track: track_no,
                        port,
                        ch: *ch,
                        key: *key,
                        vel: *vel,
                        on: tick,
                        off: tick,
                    });
                    if acc.first_on.insert((port, *ch)) {
                        acc.recs.push(Rec {
                            tick,
                            track: track_no,
                            port,
                            ch: *ch,
                            what: What::FirstNote,
                        });
                    }
                    let stack = open.entry(pack(port, *ch, *key)).or_default();
                    if stack.len() >= MIDI_MAX_OPEN_NOTES {
                        if let Some(oldest) = stack.pop_front() {
                            acc.notes[oldest as usize].off = tick;
                            acc.bump(IgnoredKind::DamagedData);
                        }
                    }
                    stack.push_back(id);
                }
                Msg::NoteOff { ch, key } => {
                    prefix = None;
                    if let Some(id) = open
                        .get_mut(&pack(port, *ch, *key))
                        .and_then(VecDeque::pop_front)
                    {
                        acc.notes[id as usize].off = tick;
                    }
                }
                Msg::PolyPressure { .. } => {
                    prefix = None;
                    acc.bump(IgnoredKind::PolyPressure);
                }
                Msg::ChannelPressure { .. } => {
                    prefix = None;
                    acc.bump(IgnoredKind::ChannelPressure);
                }
                Msg::PitchBend { ch, value } => {
                    prefix = None;
                    if *value != BEND_CENTRE {
                        acc.bump(IgnoredKind::PitchBend);
                        let n = acc.bends.entry((port, *ch)).or_insert(0);
                        *n = n.saturating_add(1);
                    }
                }
                Msg::Program { ch, program } => {
                    prefix = None;
                    acc.recs.push(Rec {
                        tick,
                        track: track_no,
                        port,
                        ch: *ch,
                        what: What::Program(*program),
                    });
                }
                Msg::Controller { ch, cc, value } => {
                    prefix = None;
                    let what = match cc {
                        0 => Some(What::BankMsb(*value)),
                        32 => Some(What::BankLsb(*value)),
                        64 => {
                            acc.bump(IgnoredKind::SustainPedal);
                            Some(What::Pedal(*value >= 64))
                        }
                        66 => {
                            acc.bump(IgnoredKind::Sostenuto);
                            None
                        }
                        2 | 7 | 11 => {
                            let previous = last_cc.insert((port, *ch, *cc), *value);
                            if previous.is_some_and(|p| p != *value) {
                                acc.bump(IgnoredKind::ControllerCurves);
                            }
                            None
                        }
                        6 => Some(What::DataEntry(*value)),
                        98 | 99 => Some(What::Nrpn),
                        100 => Some(What::RpnLsb(*value)),
                        101 => Some(What::RpnMsb(*value)),
                        _ => None,
                    };
                    if let Some(what) = what {
                        acc.recs.push(Rec {
                            tick,
                            track: track_no,
                            port,
                            ch: *ch,
                            what,
                        });
                    }
                }
                Msg::Sysex(kind) => {
                    let what = match kind {
                        Sysex::Other => {
                            acc.bump(IgnoredKind::Sysex);
                            None
                        }
                        Sysex::GsRhythm { ch, value } => Some((*ch, What::GsRhythm(*value))),
                        _ => Some((0, What::Reset)),
                    };
                    if let Some((ch, what)) = what {
                        acc.recs.push(Rec {
                            tick,
                            track: track_no,
                            port,
                            ch,
                            what,
                        });
                    }
                }
                Msg::Text { kind, bytes } => acc.texts.push(TextEvent {
                    tick,
                    track: track_no,
                    port,
                    ch: prefix,
                    kind: *kind,
                    bytes: bytes.to_vec(),
                }),
                Msg::ChannelPrefix(ch) => prefix = (*ch <= 15).then_some(*ch),
                Msg::Port(p) => port = *p,
                Msg::Tempo(us) => {
                    if !smpte {
                        acc.tempo.push((tick, *us));
                    }
                }
                Msg::Time(time) => acc.time.push((tick, *time)),
                Msg::Key { fifths, minor } => acc.keys.push(KeyEvent {
                    tick,
                    track: track_no,
                    fifths: *fifths,
                    minor: *minor,
                }),
            }
        }
        // notes still open end where their track ends
        for id in open.values().flatten() {
            let note = &mut acc.notes[*id as usize];
            note.off = end.max(note.on);
        }
    }

    let summary = channel_pass(&mut acc);
    let Acc {
        notes,
        tempo,
        time,
        mut keys,
        mut texts,
        mut ignored,
        bends,
        ..
    } = acc;

    let mut conductor = Conductor::new(ppq, format);
    conductor.smpte = smpte;
    conductor.tempo = if smpte {
        vec![TempoEvent {
            tick: 0,
            us_per_quarter: NOMINAL_US_PER_QUARTER,
        }]
    } else {
        last_per_tick(tempo)
            .into_iter()
            .map(|(tick, us_per_quarter)| TempoEvent {
                tick,
                us_per_quarter,
            })
            .collect()
    };
    conductor.time = last_per_tick(time)
        .into_iter()
        .map(|(tick, time)| TimeEvent { tick, time })
        .collect();
    keys.sort_by_key(|k| k.tick);
    conductor.keys = keys;
    texts.sort_by_key(|t| t.tick);
    conductor.texts = texts;
    conductor.programs = summary.programs;
    conductor.rhythm_channels = summary.rhythm;
    if !smpte {
        conductor.origin = find_origin(ppq, &conductor.time, &conductor.tempo, &notes);
    }
    for (kind, count) in summary.ignored {
        let n = ignored.entry(kind).or_insert(0);
        *n = n.saturating_add(count);
    }
    conductor.ignored = ignored.into_iter().filter(|(_, n)| *n > 0).collect();

    let controllers = Controllers {
        pedal: summary.pedal,
        pitch_bends: bends
            .into_iter()
            .map(|((port, ch), count)| ChannelCount { port, ch, count })
            .collect(),
        mpe_masters: summary.mpe_masters,
    };
    Ok(Source {
        conductor,
        notes,
        controllers,
    })
}

/// Sorts by tick, keeps the last of several events at one tick.
fn last_per_tick<T: Copy>(mut events: Vec<(u64, T)>) -> Vec<(u64, T)> {
    events.sort_by_key(|e| e.0);
    let mut out: Vec<(u64, T)> = Vec::with_capacity(events.len());
    for event in events {
        match out.last_mut() {
            Some(last) if last.0 == event.0 => *last = event,
            _ => out.push(event),
        }
    }
    out
}

/// What the pass in global time order produces.
struct ChannelSummary {
    programs: Vec<ProgramEvent>,
    rhythm: Vec<RhythmChannel>,
    pedal: Vec<PedalSpan>,
    mpe_masters: Vec<(u8, u8)>,
    ignored: BTreeMap<IgnoredKind, u32>,
}

#[derive(Default)]
struct Channel {
    bank_msb: Option<u8>,
    bank_lsb: Option<u8>,
    program: Option<u8>,
    rpn: (Option<u8>, Option<u8>),
    pedal_from: Option<u64>,
    started: bool,
}

/// Replays the channel-state events of all tracks in the order of (tick, track, position):
/// banks and programs, pedal intervals, RPN 6, and the rhythm channels.
fn channel_pass(acc: &mut Acc) -> ChannelSummary {
    // the records were pushed track by track; a stable sort by tick gives that order
    let mut recs = std::mem::take(&mut acc.recs);
    recs.sort_by_key(|r| r.tick);
    let mut channels: BTreeMap<(u8, u8), Channel> = BTreeMap::new();
    let mut programs = Vec::new();
    let mut pedal = Vec::new();
    let mut mpe: BTreeSet<(u8, u8)> = BTreeSet::new();
    let mut banks: BTreeMap<(u8, u8), RhythmSource> = BTreeMap::new();
    let mut gs: BTreeMap<(u8, u8), bool> = BTreeMap::new();
    let mut ignored: BTreeMap<IgnoredKind, u32> = BTreeMap::new();
    for rec in recs {
        let key = (rec.port, rec.ch);
        match rec.what {
            What::Reset => gs.clear(),
            What::GsRhythm(value) => {
                gs.insert(key, value != 0);
            }
            What::FirstNote => {
                let chan = channels.entry(key).or_default();
                chan.started = true;
                match chan.bank_msb {
                    Some(120) => {
                        banks.insert(key, RhythmSource::Gm2Bank);
                    }
                    Some(126 | 127) => {
                        banks.insert(key, RhythmSource::XgBank);
                    }
                    _ => {}
                }
            }
            What::BankMsb(v) => channels.entry(key).or_default().bank_msb = Some(v),
            What::BankLsb(v) => channels.entry(key).or_default().bank_lsb = Some(v),
            What::Program(program) => {
                let chan = channels.entry(key).or_default();
                programs.push(ProgramEvent {
                    tick: rec.tick,
                    track: rec.track,
                    port: rec.port,
                    ch: rec.ch,
                    bank_msb: chan.bank_msb,
                    bank_lsb: chan.bank_lsb,
                    program,
                });
                if chan.started && chan.program != Some(program) {
                    let n = ignored.entry(IgnoredKind::ProgramChanges).or_insert(0);
                    *n = n.saturating_add(1);
                }
                chan.program = Some(program);
            }
            What::Pedal(down) => {
                let chan = channels.entry(key).or_default();
                match (down, chan.pedal_from) {
                    (true, None) => chan.pedal_from = Some(rec.tick),
                    (false, Some(from)) => {
                        chan.pedal_from = None;
                        if rec.tick > from {
                            pedal.push(PedalSpan {
                                port: rec.port,
                                ch: rec.ch,
                                from,
                                to: rec.tick,
                            });
                        }
                    }
                    _ => {}
                }
            }
            What::RpnMsb(v) => channels.entry(key).or_default().rpn.0 = Some(v),
            What::RpnLsb(v) => channels.entry(key).or_default().rpn.1 = Some(v),
            What::Nrpn => channels.entry(key).or_default().rpn = (None, None),
            What::DataEntry(v) => {
                // RPN 6 on a master channel (the first or the last) configures MPE
                let chan = channels.entry(key).or_default();
                if chan.rpn == (Some(0), Some(6)) && v > 0 && (rec.ch == 0 || rec.ch == 15) {
                    mpe.insert(key);
                }
            }
        }
    }
    for ((port, ch), chan) in &channels {
        if let Some(from) = chan.pedal_from {
            if acc.last_tick > from {
                pedal.push(PedalSpan {
                    port: *port,
                    ch: *ch,
                    from,
                    to: acc.last_tick,
                });
            }
        }
    }
    pedal.sort_by_key(|s| (s.port, s.ch, s.from));

    let mut rhythm: Vec<RhythmChannel> = banks
        .into_iter()
        .map(|((port, ch), source)| RhythmChannel {
            port,
            ch,
            source,
            percussion: true,
        })
        .chain(
            gs.into_iter()
                .map(|((port, ch), percussion)| RhythmChannel {
                    port,
                    ch,
                    source: RhythmSource::GsSysex,
                    percussion,
                }),
        )
        .collect();
    let rank = |s: RhythmSource| match s {
        RhythmSource::GsSysex => 0,
        RhythmSource::Gm2Bank => 1,
        RhythmSource::XgBank => 2,
    };
    rhythm.sort_by_key(|r| (r.port, r.ch, rank(r.source)));
    ChannelSummary {
        programs,
        rhythm,
        pedal,
        mpe_masters: mpe.into_iter().collect(),
        ignored,
    }
}

/// The origin check of the module comment: the tick where the music starts, 0 when the file
/// shows no sign of a grace-note shift.
fn find_origin(ppq: u32, time: &[TimeEvent], tempo: &[TempoEvent], notes: &[SrcNote]) -> u64 {
    let quarter = u64::from(ppq);
    // the first event after tick 0 and whether it repeats what is in effect at tick 0
    let time_repeat = match (time.first(), time.get(1)) {
        (Some(a), Some(b)) if a.tick == 0 && b.time == a.time => Some(b.tick),
        _ => None,
    };
    let tempo_repeat = match (tempo.first(), tempo.get(1)) {
        (Some(a), Some(b)) if a.tick == 0 && b.us_per_quarter == a.us_per_quarter => Some(b.tick),
        _ => None,
    };
    let Some(t0) = [time_repeat, tempo_repeat]
        .into_iter()
        .flatten()
        .filter(|t| *t > 0 && *t < quarter)
        .min()
    else {
        return 0;
    };
    let (mut before, mut at) = (false, false);
    for note in notes {
        if note.on < t0 {
            before = true;
            if note.off > t0 {
                return 0;
            }
        } else if note.on == t0 {
            at = true;
        }
    }
    if before && at {
        t0
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::super::smf;
    use super::super::test_smf::{
        chunk, Division as BDivision, Smf as Build, Track as BTrack, GM_RESET, GS_RESET, XG_RESET,
    };
    use super::*;
    use crate::MIDI_MAX_TRACKS;

    fn source(build: &Build) -> Source {
        let bytes = build.bytes();
        read(&smf::read(&bytes).unwrap()).unwrap()
    }

    /// `(on, off, ch, key, vel)` of every note, in id order.
    fn notes(src: &Source) -> Vec<(u64, u64, u8, u8, u8)> {
        src.notes
            .iter()
            .map(|n| (n.on, n.off, n.ch, n.key, n.vel))
            .collect()
    }

    fn format0(track: BTrack) -> Build {
        Build::format0(480).track(track)
    }

    fn ignored(src: &Source, kind: IgnoredKind) -> u32 {
        src.conductor
            .ignored
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |(_, n)| *n)
    }

    // ---- pairing ------------------------------------------------------------------------

    #[test]
    fn a_note_runs_from_its_on_to_its_off() {
        let s = source(&format0(BTrack::new().note(0, 480, 0, 60, 80)));
        assert_eq!(notes(&s), [(0, 480, 0, 60, 80)]);
        assert_eq!(s.notes[0].id, 0);
        assert_eq!((s.notes[0].track, s.notes[0].port), (0, 0));
    }

    #[test]
    fn an_off_ends_the_oldest_open_note_of_its_key() {
        // on 0, on 240, off 480, off 720: first in, first out
        let fifo = format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note_on(240, 0, 60, 81)
                .note_off(480, 0, 60)
                .note_off(720, 0, 60),
        );
        assert_eq!(
            notes(&source(&fifo)),
            [(0, 480, 0, 60, 80), (240, 720, 0, 60, 81)]
        );
        // on 0, on 240, off 480, off 960
        let nested = format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note_on(240, 0, 60, 81)
                .note_off(480, 0, 60)
                .note_off(960, 0, 60),
        );
        assert_eq!(
            notes(&source(&nested)),
            [(0, 480, 0, 60, 80), (240, 960, 0, 60, 81)]
        );
    }

    #[test]
    fn note_ons_at_one_tick_are_separate_notes() {
        let unison = format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note_on(0, 0, 60, 90)
                .note_off(480, 0, 60)
                .note_off(960, 0, 60),
        );
        assert_eq!(
            notes(&source(&unison)),
            [(0, 480, 0, 60, 80), (0, 960, 0, 60, 90)]
        );
    }

    #[test]
    fn a_retrigger_without_note_off_keeps_both_notes() {
        let s = source(&format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note_on(480, 0, 60, 80)
                .note_off(960, 0, 60),
        ));
        // the first off ends the oldest; the second note runs to the end of the track
        assert_eq!(notes(&s), [(0, 960, 0, 60, 80), (480, 960, 0, 60, 80)]);
    }

    #[test]
    fn same_tick_order_of_off_and_on_pairs_the_same() {
        let off_first = format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note_off(480, 0, 60)
                .note_on(480, 0, 60, 80)
                .note_off(960, 0, 60),
        );
        let on_first = format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note_on(480, 0, 60, 80)
                .note_off(480, 0, 60)
                .note_off(960, 0, 60),
        );
        let expected = [(0, 480, 0, 60, 80), (480, 960, 0, 60, 80)];
        assert_eq!(notes(&source(&off_first)), expected);
        assert_eq!(notes(&source(&on_first)), expected);
    }

    #[test]
    fn velocity_zero_ends_a_note_and_a_stray_off_is_ignored() {
        let s = source(&format0(
            BTrack::new()
                .note_off(0, 0, 61) // never sounded
                .note_on_zero(10, 0, 62) // never sounded
                .note(20, 100, 0, 60, 80)
                .note_on(200, 1, 64, 70)
                .note_on_zero(300, 1, 64),
        ));
        assert_eq!(notes(&s), [(20, 120, 0, 60, 80), (200, 300, 1, 64, 70)]);
    }

    #[test]
    fn notes_without_an_off_end_at_the_last_event_of_the_track() {
        let with_end = format0(
            BTrack::new()
                .note_on(0, 0, 60, 80)
                .note(480, 480, 0, 62, 80)
                .end_at(3840),
        );
        assert_eq!(
            notes(&source(&with_end)),
            [(0, 3840, 0, 60, 80), (480, 960, 0, 62, 80)]
        );
        // without an end-of-track event: the last event
        let no_end = format0(
            BTrack::new()
                .no_end_of_track()
                .note_on(0, 0, 60, 80)
                .note(480, 480, 0, 62, 80),
        );
        assert_eq!(notes(&source(&no_end))[0], (0, 960, 0, 60, 80));
        // a note-on at the very end has length 0
        let last = format0(BTrack::new().note_on(100, 0, 60, 80));
        assert_eq!(notes(&source(&last)), [(100, 100, 0, 60, 80)]);
    }

    #[test]
    fn zero_length_notes_stay_for_the_stage_that_decides() {
        let s = source(&format0(
            BTrack::new()
                .note(0, 480, 0, 60, 80)
                .note(480, 0, 0, 62, 80)
                .note(480, 480, 0, 64, 80),
        ));
        assert_eq!(
            notes(&s),
            [
                (0, 480, 0, 60, 80),
                (480, 480, 0, 62, 80),
                (480, 960, 0, 64, 80)
            ]
        );
    }

    #[test]
    fn pairing_is_per_channel_port_and_track() {
        let s = source(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .note_on(0, 0, 60, 80) // channel 0 port 0
                        .note_on(0, 1, 60, 81) // channel 1
                        .port(10, 1)
                        .note_on(10, 0, 60, 82) // channel 0 port 1
                        .note_off(100, 0, 60) // port 1
                        .port(110, 0)
                        .note_off(200, 1, 60)
                        .note_off(300, 0, 60),
                )
                .track(
                    // the same key and channel in another track: its own FIFO
                    BTrack::new().note_on(50, 0, 60, 83).note_off(60, 0, 60),
                ),
        );
        assert_eq!(
            notes(&s),
            [
                (0, 300, 0, 60, 80),
                (0, 200, 1, 60, 81),
                (10, 100, 0, 60, 82),
                (50, 60, 0, 60, 83),
            ]
        );
        let ports: Vec<_> = s.notes.iter().map(|n| (n.track, n.port)).collect();
        assert_eq!(ports, [(0, 0), (0, 0), (0, 1), (1, 0)]);
    }

    #[test]
    fn note_ids_follow_the_note_on_events_track_by_track() {
        let s = source(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .note(100, 50, 0, 60, 80)
                        .note(0, 50, 0, 62, 80),
                )
                .track(BTrack::new().note(0, 50, 1, 64, 80)),
        );
        let ids: Vec<_> = s.notes.iter().map(|n| (n.id, n.track, n.key)).collect();
        // within a track the events are in tick order (the builder sorts them)
        assert_eq!(ids, [(0, 0, 62), (1, 0, 60), (2, 1, 64)]);
    }

    #[test]
    fn the_open_note_stack_is_bounded_at_128() {
        let mut t = BTrack::new();
        for i in 0..MIDI_MAX_OPEN_NOTES as u64 {
            t = t.note_on(i, 0, 60, 80);
        }
        let s = source(&format0(t.end_at(1000)));
        assert_eq!(s.notes.len(), 128);
        assert_eq!(ignored(&s, IgnoredKind::DamagedData), 0);
        assert!(s.notes.iter().all(|n| n.off == 1000));

        // the 129th closes the oldest at its own onset
        let mut t = BTrack::new();
        for i in 0..=MIDI_MAX_OPEN_NOTES as u64 {
            t = t.note_on(i, 0, 60, 80);
        }
        let s = source(&format0(t.end_at(1000)));
        assert_eq!(s.notes.len(), 129);
        assert_eq!((s.notes[0].on, s.notes[0].off), (0, 128));
        assert!(s.notes[1..].iter().all(|n| n.off == 1000));
        assert_eq!(ignored(&s, IgnoredKind::DamagedData), 1);
    }

    // ---- conductor ----------------------------------------------------------------------

    #[test]
    fn tempo_and_meter_events_merge_over_all_tracks() {
        let s = source(
            &Build::format1(480)
                .track(BTrack::new().tempo(0, 500_000).time_sig(0, 4, 4))
                .track(
                    // the tempo of a note track counts too
                    BTrack::new().tempo(960, 750_000).time_sig(1920, 3, 4),
                ),
        );
        let tempo: Vec<_> = s
            .conductor
            .tempo
            .iter()
            .map(|t| (t.tick, t.us_per_quarter))
            .collect();
        assert_eq!(tempo, [(0, 500_000), (960, 750_000)]);
        let time: Vec<_> = s
            .conductor
            .time
            .iter()
            .map(|t| (t.tick, t.time.num))
            .collect();
        assert_eq!(time, [(0, 4), (1920, 3)]);
        assert_eq!(s.conductor.format, 1);
        assert_eq!(s.conductor.ppq, 480);
    }

    #[test]
    fn of_two_events_at_one_tick_the_later_wins() {
        // the same track: the later event
        let s = source(&format0(
            BTrack::new()
                .tempo(0, 500_000)
                .tempo(0, 750_000)
                .time_sig(0, 4, 4)
                .time_sig(0, 3, 4),
        ));
        assert_eq!(s.conductor.tempo.len(), 1);
        assert_eq!(s.conductor.tempo[0].us_per_quarter, 750_000);
        assert_eq!(s.conductor.time.len(), 1);
        assert_eq!(s.conductor.time[0].time.num, 3);
        // two tracks: the later track
        let s = source(
            &Build::format1(480)
                .track(BTrack::new().tempo(0, 500_000))
                .track(BTrack::new().tempo(0, 600_000)),
        );
        assert_eq!(s.conductor.tempo.len(), 1);
        assert_eq!(s.conductor.tempo[0].us_per_quarter, 600_000);
    }

    #[test]
    fn events_are_ordered_by_tick_across_tracks() {
        let s = source(
            &Build::format1(480)
                .track(BTrack::new().tempo(1000, 400_000))
                .track(BTrack::new().tempo(10, 500_000)),
        );
        let ticks: Vec<_> = s.conductor.tempo.iter().map(|t| t.tick).collect();
        assert_eq!(ticks, [10, 1000]);
    }

    #[test]
    fn key_events_stay_per_track() {
        let s = source(
            &Build::format1(480)
                .track(BTrack::new().key_sig(0, 2, false))
                .track(BTrack::new().key_sig(0, -3, true).key_sig(960, 0, false)),
        );
        let keys: Vec<_> = s
            .conductor
            .keys
            .iter()
            .map(|k| (k.tick, k.track, k.fifths, k.minor))
            .collect();
        assert_eq!(
            keys,
            [(0, 0, 2, false), (0, 1, -3, true), (960, 1, 0, false)]
        );
    }

    #[test]
    fn texts_keep_port_prefix_track_and_order() {
        let s = source(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .name(0, "Conductor")
                        .port(0, 3)
                        .channel_prefix(0, 4)
                        .name(0, "Flute")
                        .channel_prefix(0, 40) // out of range: none
                        .instrument(0, "x")
                        .channel_prefix(0, 5)
                        .note_on(1, 5, 60, 80) // a channel event clears the prefix
                        .lyric(2, "b")
                        .lyric(2, "c"),
                )
                .track(BTrack::new().lyric(2, "a-track-1").lyric(1, "z")),
        );
        let t: Vec<_> = s
            .conductor
            .texts
            .iter()
            .map(|t| {
                (
                    t.tick,
                    t.track,
                    t.port,
                    t.ch,
                    String::from_utf8(t.bytes.clone()).unwrap(),
                )
            })
            .collect();
        assert_eq!(
            t,
            [
                (0, 0, 0, None, "Conductor".to_string()),
                (0, 0, 3, Some(4), "Flute".to_string()),
                (0, 0, 3, None, "x".to_string()),
                (1, 1, 0, None, "z".to_string()),
                (2, 0, 3, None, "b".to_string()),
                (2, 0, 3, None, "c".to_string()),
                (2, 1, 0, None, "a-track-1".to_string()),
            ]
        );
    }

    #[test]
    fn hundred_thousand_lyrics_stay_bounded() {
        let mut t = BTrack::new();
        for i in 0..100_000u64 {
            t = t.lyric(i / 7, "la");
        }
        let s = source(&format0(t.note(0, 480, 0, 60, 80)));
        assert_eq!(s.conductor.texts.len(), 100_000);
        assert!(s.conductor.texts.windows(2).all(|w| w[0].tick <= w[1].tick));
    }

    #[test]
    fn programs_carry_the_bank_selected_before_them() {
        let s = source(&format0(
            BTrack::new()
                .program(0, 0, 0)
                .bank(100, 0, 1, 2)
                .program(100, 0, 40)
                .note(200, 100, 0, 60, 80)
                .program(240, 0, 73)
                .program(300, 1, 5),
        ));
        let p: Vec<_> = s
            .conductor
            .programs
            .iter()
            .map(|p| (p.tick, p.ch, p.bank_msb, p.bank_lsb, p.program))
            .collect();
        assert_eq!(
            p,
            [
                (0, 0, None, None, 0),
                (100, 0, Some(1), Some(2), 40),
                (240, 0, Some(1), Some(2), 73),
                (300, 1, None, None, 5),
            ]
        );
        // only the change after channel 0's first note counts; channel 1 has no note
        assert_eq!(ignored(&s, IgnoredKind::ProgramChanges), 1);
    }

    #[test]
    fn program_changes_to_the_same_program_are_no_change() {
        let s = source(&format0(
            BTrack::new()
                .program(0, 0, 40)
                .note(0, 480, 0, 60, 80)
                .program(480, 0, 40)
                .note(480, 480, 0, 60, 80),
        ));
        assert_eq!(ignored(&s, IgnoredKind::ProgramChanges), 0);
        assert_eq!(s.conductor.programs.len(), 2);
    }

    // ---- rhythm channels ----------------------------------------------------------------

    fn rhythm(src: &Source) -> Vec<(u8, u8, RhythmSource, bool)> {
        src.conductor
            .rhythm_channels
            .iter()
            .map(|r| (r.port, r.ch, r.source, r.percussion))
            .collect()
    }

    #[test]
    fn a_bank_selected_before_the_first_note_marks_a_rhythm_channel() {
        let s = source(&format0(
            BTrack::new()
                .bank(0, 0, 120, 0)
                .bank(0, 1, 127, 0)
                .bank(0, 2, 126, 0)
                .bank(0, 3, 0, 0)
                .note(0, 100, 0, 36, 80)
                .note(0, 100, 1, 36, 80)
                .note(0, 100, 2, 36, 80)
                .note(0, 100, 3, 36, 80)
                // selected after the first note: not a rhythm channel
                .note(0, 100, 4, 36, 80)
                .bank(50, 4, 120, 0),
        ));
        assert_eq!(
            rhythm(&s),
            [
                (0, 0, RhythmSource::Gm2Bank, true),
                (0, 1, RhythmSource::XgBank, true),
                (0, 2, RhythmSource::XgBank, true),
            ]
        );
    }

    fn gs_rhythm_message(block: u8, value: u8) -> Vec<u8> {
        let mut body = vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x10 | block, 0x15, value];
        body.push(super::super::test_smf::roland_checksum(&body[4..]));
        body.push(0xF7);
        body
    }

    #[test]
    fn the_gs_rhythm_message_marks_and_unmarks_channels() {
        let s = source(&format0(
            BTrack::new()
                .sysex(0, &gs_rhythm_message(2, 1)) // part 2 = channel 1 on
                .sysex(0, &gs_rhythm_message(0, 0)) // part 10 = channel 9 off
                .note(0, 100, 1, 36, 80),
        ));
        assert_eq!(
            rhythm(&s),
            [
                (0, 1, RhythmSource::GsSysex, true),
                (0, 9, RhythmSource::GsSysex, false),
            ]
        );
        // a reset after it clears it
        let s = source(&format0(
            BTrack::new()
                .sysex(0, &gs_rhythm_message(2, 1))
                .sysex(10, &GS_RESET)
                .note(20, 100, 1, 36, 80),
        ));
        assert_eq!(rhythm(&s), []);
    }

    #[test]
    fn resets_and_the_rhythm_message_are_not_ignored_sysex() {
        let s = source(&format0(
            BTrack::new()
                .sysex(0, &GM_RESET)
                .sysex(0, &GS_RESET)
                .sysex(0, &XG_RESET)
                .sysex(0, &gs_rhythm_message(1, 1))
                .note(0, 100, 0, 60, 80),
        ));
        assert_eq!(ignored(&s, IgnoredKind::Sysex), 0);
        let s = source(&format0(
            BTrack::new()
                .sysex(0, &[0x43, 0x12, 0x00, 0xF7])
                .sysex(0, &[0x43, 0x12, 0x01, 0xF7])
                .note(0, 100, 0, 60, 80),
        ));
        assert_eq!(ignored(&s, IgnoredKind::Sysex), 2);
    }

    // ---- controllers --------------------------------------------------------------------

    #[test]
    fn pedal_intervals_are_kept_per_channel() {
        let s = source(
            &Build::format1(480)
                .track(
                    BTrack::new()
                        .cc(100, 0, 64, 127)
                        .cc(200, 0, 64, 0)
                        .cc(300, 0, 64, 127)
                        .cc(350, 0, 64, 100) // still down
                        .cc(400, 0, 64, 63) // up at 63
                        .cc(500, 1, 64, 127)
                        .cc(500, 1, 64, 127)
                        .cc(600, 1, 64, 0)
                        .note(0, 1000, 0, 60, 80),
                )
                .track(BTrack::new().cc(50, 2, 64, 127).end_at(900)),
        );
        let spans: Vec<_> = s
            .controllers
            .pedal
            .iter()
            .map(|p| (p.port, p.ch, p.from, p.to))
            .collect();
        // channel 2's pedal stays down until the end of the file (the longest track, 1000)
        assert_eq!(
            spans,
            [
                (0, 0, 100, 200),
                (0, 0, 300, 400),
                (0, 1, 500, 600),
                (0, 2, 50, 1000)
            ]
        );
        assert_eq!(ignored(&s, IgnoredKind::SustainPedal), 9);
    }

    #[test]
    fn a_pedal_press_across_tracks_follows_global_time() {
        let s = source(
            &Build::format1(480)
                .track(BTrack::new().cc(300, 0, 64, 0))
                .track(BTrack::new().cc(100, 0, 64, 127)),
        );
        let spans: Vec<_> = s.controllers.pedal.iter().map(|p| (p.from, p.to)).collect();
        assert_eq!(spans, [(100, 300)]);
    }

    #[test]
    fn pitch_bends_are_counted_per_channel_and_the_centre_is_not_a_bend() {
        let s = source(&format0(
            BTrack::new()
                .bend(0, 0, 8192)
                .bend(10, 0, 9000)
                .bend(20, 0, 7000)
                .bend(30, 3, 9000)
                .note(0, 100, 0, 60, 80),
        ));
        let counts: Vec<_> = s
            .controllers
            .pitch_bends
            .iter()
            .map(|c| (c.port, c.ch, c.count))
            .collect();
        assert_eq!(counts, [(0, 0, 2), (0, 3, 1)]);
        assert_eq!(ignored(&s, IgnoredKind::PitchBend), 3);
    }

    #[test]
    fn mpe_configuration_messages_name_the_master_channel() {
        let mpe = |ch: u8, value: u8| {
            BTrack::new()
                .cc(0, ch, 101, 0)
                .cc(0, ch, 100, 6)
                .cc(0, ch, 6, value)
        };
        let s = source(&format0(mpe(0, 15).note(0, 10, 1, 60, 80)));
        assert_eq!(s.controllers.mpe_masters, [(0, 0)]);
        let s = source(&format0(mpe(15, 7).note(0, 10, 1, 60, 80)));
        assert_eq!(s.controllers.mpe_masters, [(0, 15)]);
        // not on a master channel, value 0 (MPE off), or another parameter
        for track in [
            mpe(3, 15),
            mpe(0, 0),
            BTrack::new()
                .cc(0, 0, 101, 0)
                .cc(0, 0, 100, 0)
                .cc(0, 0, 6, 12),
            BTrack::new()
                .cc(0, 0, 101, 0)
                .cc(0, 0, 100, 6)
                .cc(0, 0, 99, 1)
                .cc(0, 0, 6, 15),
        ] {
            let s = source(&format0(track.note(0, 10, 1, 60, 80)));
            assert!(s.controllers.mpe_masters.is_empty());
        }
    }

    #[test]
    fn counted_kinds_of_ignored_data() {
        let s = source(&format0(
            BTrack::new()
                .cc(0, 0, 7, 100) // the first value is a setting
                .cc(10, 0, 7, 100) // the same value: no change
                .cc(20, 0, 7, 90)
                .cc(30, 0, 11, 90)
                .cc(40, 0, 11, 91)
                .cc(50, 1, 2, 5)
                .cc(60, 1, 2, 6)
                .cc(70, 0, 66, 127)
                .channel_pressure(80, 0, 10)
                .channel_pressure(90, 0, 11)
                .poly_pressure(100, 0, 60, 3)
                .note(0, 480, 0, 60, 80),
        ));
        assert_eq!(ignored(&s, IgnoredKind::ControllerCurves), 3);
        assert_eq!(ignored(&s, IgnoredKind::Sostenuto), 1);
        assert_eq!(ignored(&s, IgnoredKind::ChannelPressure), 2);
        assert_eq!(ignored(&s, IgnoredKind::PolyPressure), 1);
        // the list is sorted by kind and has no zero entries
        let kinds: Vec<_> = s.conductor.ignored.iter().map(|(k, _)| *k).collect();
        let mut sorted = kinds.clone();
        sorted.sort();
        assert_eq!(kinds, sorted);
        assert!(s.conductor.ignored.iter().all(|(_, n)| *n > 0));
    }

    // ---- formats, damage and wrappers ---------------------------------------------------

    #[test]
    fn format_2_reads_the_first_pattern_only() {
        let s = source(
            &Build::format2(480)
                .track(BTrack::new().tempo(0, 500_000).note(0, 480, 0, 60, 80))
                .track(BTrack::new().tempo(0, 600_000).note(0, 480, 0, 67, 80))
                .track(BTrack::new().tempo(0, 700_000))
                .track(BTrack::new().note(0, 480, 0, 72, 80)),
        );
        assert_eq!(notes(&s), [(0, 480, 0, 60, 80)]);
        assert_eq!(s.conductor.tempo.len(), 1);
        assert_eq!(s.conductor.tempo[0].us_per_quarter, 500_000);
        assert_eq!(s.conductor.format, 2);
        // patterns with notes are counted, the one without is not
        assert_eq!(ignored(&s, IgnoredKind::FurtherPatterns), 2);
    }

    #[test]
    fn an_invalid_format_number_reads_as_format_1() {
        let mut bytes = Build::format1(480)
            .track(BTrack::new().note(0, 480, 0, 60, 80))
            .track(BTrack::new().note(0, 480, 0, 62, 80))
            .bytes();
        bytes[8..10].copy_from_slice(&3u16.to_be_bytes());
        let s = read(&smf::read(&bytes).unwrap()).unwrap();
        assert_eq!(s.conductor.format, 1);
        assert_eq!(s.notes.len(), 2);
    }

    #[test]
    fn damaged_tracks_and_further_tracks_are_counted() {
        let mut bytes = Build::format1(480)
            .track(
                BTrack::new()
                    .note(0, 480, 0, 60, 80)
                    .tail(&[0x8F, 0xFF, 0xFF, 0xFF, 0x7F]),
            )
            .bytes();
        // the five-byte delta is after the end-of-track event: not read, not damage
        let s = read(&smf::read(&bytes).unwrap()).unwrap();
        assert_eq!(ignored(&s, IgnoredKind::DamagedData), 0);
        // without the end-of-track event it is
        bytes = Build::format1(480)
            .track(
                BTrack::new()
                    .no_end_of_track()
                    .note(0, 480, 0, 60, 80)
                    .tail(&[0x8F, 0xFF, 0xFF, 0xFF, 0x7F]),
            )
            .bytes();
        let s = read(&smf::read(&bytes).unwrap()).unwrap();
        assert_eq!(ignored(&s, IgnoredKind::DamagedData), 1);
        assert_eq!(notes(&s), [(0, 480, 0, 60, 80)]);

        let mut head = chunk(b"MThd", &[0, 1, 0xFF, 0xFF, 0x01, 0xE0]);
        for _ in 0..MIDI_MAX_TRACKS + 3 {
            head.extend(chunk(b"MTrk", &[]));
        }
        let s = read(&smf::read(&head).unwrap()).unwrap();
        assert_eq!(ignored(&s, IgnoredKind::FurtherTracks), 3);
    }

    #[test]
    fn a_file_without_notes_reads_as_empty_source() {
        let s = source(&format0(
            BTrack::new().tempo(0, 500_000).key_sig(0, 0, false),
        ));
        assert!(s.notes.is_empty());
        assert_eq!(s.conductor.tempo.len(), 1);
        let header_only = chunk(b"MThd", &[0, 1, 0, 0, 0x01, 0xE0]);
        let s = read(&smf::read(&header_only).unwrap()).unwrap();
        assert!(s.notes.is_empty() && s.conductor.tempo.is_empty());
    }

    // ---- SMPTE --------------------------------------------------------------------------

    #[test]
    fn smpte_ticks_become_nominal_ticks_at_120_per_minute() {
        // 25 fps x 40 = 1000 ticks per second: half a second is 500 ticks = 120 nominal
        let s = source(
            &Build::new(
                1,
                BDivision::Smpte {
                    fps: 25,
                    ticks_per_frame: 40,
                },
            )
            .track(
                BTrack::new()
                    .tempo(0, 800_000) // meaningless in an SMPTE file
                    .note(0, 500, 0, 60, 80)
                    .note(500, 500, 0, 62, 80)
                    .time_sig(1000, 3, 4),
            ),
        );
        assert_eq!(s.conductor.ppq, NOMINAL_PPQ);
        assert!(s.conductor.smpte);
        assert_eq!(notes(&s), [(0, 120, 0, 60, 80), (120, 240, 0, 62, 80)]);
        assert_eq!(s.conductor.tempo.len(), 1);
        assert_eq!(
            (
                s.conductor.tempo[0].tick,
                s.conductor.tempo[0].us_per_quarter
            ),
            (0, 500_000)
        );
        assert_eq!(s.conductor.time[0].tick, 240);
    }

    #[test]
    fn smpte_frame_rates_give_the_ticks_per_second() {
        // one second in each rate is 240 nominal ticks; 29 fps is 29.97
        for (fps, sub, one_second) in [(24u8, 4u8, 96u32), (25, 40, 1000), (30, 80, 2400)] {
            let s = source(
                &Build::new(
                    1,
                    BDivision::Smpte {
                        fps,
                        ticks_per_frame: sub,
                    },
                )
                .track(BTrack::new().note(0, u64::from(one_second), 0, 60, 80)),
            );
            assert_eq!(s.notes[0].off, 240, "{fps} fps");
        }
        let s = source(
            &Build::new(
                1,
                BDivision::Smpte {
                    fps: 29,
                    ticks_per_frame: 100,
                },
            )
            .track(BTrack::new().note(0, 2997, 0, 60, 80)),
        );
        assert_eq!(s.notes[0].off, 240);
    }

    // ---- origin -------------------------------------------------------------------------

    /// LilyPond's output for a piece that starts with a grace note of 43 ticks at 384: the
    /// conductor events are written again at 43 and the main notes start there.
    fn graced(time_again: Option<(u8, u8)>, grace_len: u64, main_at: u64) -> Build {
        let mut conductor = BTrack::new()
            .name(0, "T")
            .time_sig(0, 4, 4)
            .tempo(0, 500_000);
        if let Some((n, d)) = time_again {
            conductor = conductor.time_sig(43, n, d);
        }
        Build::format1(384).track(conductor).track(
            BTrack::new()
                .key_sig(0, 0, false)
                .note(0, grace_len, 0, 60, 90)
                .note(main_at, 384, 0, 62, 90),
        )
    }

    #[test]
    fn a_piece_that_starts_with_graces_has_its_origin_after_them() {
        let s = source(&graced(Some((4, 4)), 43, 43));
        assert_eq!(s.conductor.origin, 43);
        // two graces that fill the 43 ticks
        let two = Build::format1(384)
            .track(BTrack::new().time_sig(0, 3, 4).time_sig(43, 3, 4))
            .track(
                BTrack::new()
                    .note(0, 21, 0, 60, 90)
                    .note(22, 21, 0, 61, 90)
                    .note(43, 384, 0, 62, 90),
            );
        assert_eq!(source(&two).conductor.origin, 43);
    }

    #[test]
    fn a_repeated_tempo_event_is_evidence_too() {
        let s = source(
            &Build::format1(384)
                .track(BTrack::new().tempo(0, 500_000).tempo(21, 500_000))
                .track(
                    BTrack::new()
                        .note(0, 21, 0, 60, 90)
                        .note(21, 384, 0, 62, 90),
                ),
        );
        assert_eq!(s.conductor.origin, 21);
    }

    #[test]
    fn no_origin_without_the_repeated_events() {
        // no repeat of the time signature
        assert_eq!(source(&graced(None, 43, 43)).conductor.origin, 0);
        // another meter at 43 is a real change
        assert_eq!(source(&graced(Some((3, 4)), 43, 43)).conductor.origin, 0);
        // a file that simply starts at tick 43 (no earlier note)
        let late = Build::format1(384)
            .track(BTrack::new().time_sig(0, 4, 4).time_sig(43, 4, 4))
            .track(BTrack::new().note(43, 384, 0, 62, 90));
        assert_eq!(source(&late).conductor.origin, 0);
    }

    #[test]
    fn no_origin_when_a_note_sounds_across_it_or_nothing_starts_there() {
        // a note from 0 to 100 is no grace of 43 ticks
        assert_eq!(source(&graced(Some((4, 4)), 100, 43)).conductor.origin, 0);
        // nothing starts at 43
        assert_eq!(source(&graced(Some((4, 4)), 43, 100)).conductor.origin, 0);
    }

    #[test]
    fn no_origin_at_or_beyond_one_quarter() {
        let s = source(
            &Build::format1(384)
                .track(BTrack::new().time_sig(0, 4, 4).time_sig(384, 4, 4))
                .track(
                    BTrack::new()
                        .note(0, 384, 0, 60, 90)
                        .note(384, 384, 0, 62, 90),
                ),
        );
        assert_eq!(s.conductor.origin, 0);
    }

    #[test]
    fn smpte_files_have_no_origin_check() {
        let s = source(
            &Build::new(
                1,
                BDivision::Smpte {
                    fps: 25,
                    ticks_per_frame: 40,
                },
            )
            .track(BTrack::new().time_sig(0, 4, 4).time_sig(5, 4, 4))
            .track(BTrack::new().note(0, 5, 0, 60, 90).note(5, 500, 0, 62, 90)),
        );
        assert_eq!(s.conductor.origin, 0);
    }
}
