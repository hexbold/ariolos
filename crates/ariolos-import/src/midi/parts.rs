//! S2, parts and staves: the source key of a note, the format 0 and 1 rules, multi-staff
//! parts, MPE, chord playback tracks, percussion, part ids, the instrument and display-name
//! rules.
//!
//! Input: [`Source`]. Output: [`SourcePart`]s, plus the notes no part writes (pitched
//! zero-length notes, chord playback) and the counts for `midi_not_imported`. The instrument
//! choice does not change anything here: ids, order and staves come from the file alone, so
//! analyze, build and check agree.
//!
//! Rules, in the order they run:
//!
//! 1. **Sources.** A note's source is (track, port, channel). Percussion is decided per
//!    source (`drums::percussion_of`). A pitched zero-length note is dropped
//!    (`zero_length_notes`); a drum note keeps its place (S13 gives it a length). Only
//!    sources with notes left become parts.
//! 2. **Chord playback.** In a file that carries LilyPond's `creator:` text, a track without
//!    a name or an instrument name whose notes are block chords (at least 75 % of them in
//!    onset groups of two or more within a 16th) is a ChordNames context: no part, its notes
//!    dropped, counted as `midi_not_imported` "chord playback". Only beside a named pitched
//!    track: LilyPond leaves the track of an unnamed staff unnamed too, so in a file without
//!    named staves such tracks are staves.
//! 3. **Format 1 (and the one pattern of format 2), per track.** Percussion sources become
//!    parts of their own. The pitched channels: MPE (an MPE configuration on the port, or one
//!    program rotated over four or more channels that all bend) is one part. Else the main
//!    channel is the one of the track's first program change on a channel with notes
//!    (notation programs write the instrument's own channel first), without one the channel
//!    with most notes; channels with the main program or an articulation sibling of it
//!    (`tables::is_sibling`) stay in its staff, and so does a channel that only sounds while
//!    that staff is silent (MuseScore's mid-staff instrument change, flute then piccolo;
//!    counted as `midi_not_imported` "program changes"); more than two other channels: the
//!    format 0 rule for the track's pitched channels; else each other channel is a part.
//! 4. **Format 0 (and such tracks).** One part per channel in channel order; two consecutive
//!    channels with the same keyboard program form one two-staff part, unless both have
//!    channel names that differ after stripping a hand suffix.
//! 5. **Multi-staff parts (format 1).** Consecutive tracks that each gave one pitched staff
//!    join, at most two staves (three for an organ whose third track is a pedal), by the
//!    first rule that applies: (i) the same port and channel, the later track without a
//!    program change of its own (MuseScore, Ariolos); (ii) the same keyboard instrument name
//!    (meta 0x04) and the same LilyPond context name after stripping a hand suffix
//!    (`pianoUpper:` + `pianoLower:`); (iii) the same display name, the first with a keyboard
//!    program and the later without a program change (MuseScore pianos on two channels).
//!    Two unnamed tracks on two channels stay two parts even with one keyboard program:
//!    MuseScore writes its unnamed parts so (format 0's channel pairing is no rule here).
//! 6. **Ids** `P1..Pn` in the order of each part's first source (track, port, channel).
//!    More than `MAX_PARTS` parts: `too_large`; none: `empty`.
//! 7. **Program** of a part: its first track's first program change on a channel of its
//!    first staff, preferring one that is not an articulation sound (tremolo, pizzicato,
//!    mute); else the program in effect on the main channel at its first note (also set by
//!    another track, as for MuseScore's second piano track).
//! 8. **Instrument**, first rule that applies: (1) the instrument name (meta 0x04, else the
//!    program name 0x08) is a catalogue name; (2) no program, or program 0, with a track name
//!    the catalogue recognises: the name; (3) a program and a recognised name: the program
//!    when the name's instrument is of the program's kind (`tables::same_kind`), the name
//!    shares a word with the program's label, or the name is a voice range and the program a
//!    voice; else the name; (4) the program; (5) acoustic grand. Percussion: drums.
//! 9. **Display name**: the track's name (a channel's own name for a part split from
//!    channels), unless it is a LilyPond context name or a placeholder: then the catalogue
//!    label; a part split from a track or a format 0 file without a name of its own gets the
//!    label and its channel, "Piano (ch 2)".

use std::collections::{BTreeMap, BTreeSet};

use super::drums;
use super::model::{
    Analysis, Candidate, Decision, DropReason, IgnoredKind, NoteFate, PartOrigin, PercSource,
    ProgramEvent, Source, SourceKey, SourcePart, SrcNote, StaffSource, Stage,
};
use super::tables::{self, Hand};
use super::text::{self, Texts};
use crate::catalogue;
use crate::failure::{FailureCode, ImportFailure};
use crate::MAX_PARTS;

/// What S2 decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PartsOut {
    pub parts: Vec<SourcePart>,
    /// Notes no part writes, by note id.
    pub dropped: Vec<(u32, DropReason)>,
    /// Counts for `midi_not_imported`: chord playback tracks, instrument changes.
    pub ignored: Vec<(IgnoredKind, u32)>,
    /// One decision per part: the instrument rule and how its staves came about.
    pub decisions: Vec<Decision>,
}

/// S2 on an analysis after S1: fills `parts`, marks the dropped notes in the note map, adds
/// the counts to `conductor.ignored` and, with `explain`, the decisions.
pub(crate) fn apply(a: &mut Analysis, explain: bool) -> Result<(), ImportFailure> {
    let out = run(&a.source)?;
    for (id, why) in &out.dropped {
        if let Some(fate) = a.note_map.get_mut(*id as usize) {
            *fate = NoteFate::Dropped(*why);
        }
    }
    if !out.ignored.is_empty() {
        let ignored = &mut a.source.conductor.ignored;
        for (kind, n) in out.ignored {
            match ignored.iter_mut().find(|(k, _)| *k == kind) {
                Some(e) => e.1 = e.1.saturating_add(n),
                None => ignored.push((kind, n)),
            }
        }
        ignored.sort_by_key(|(k, _)| *k);
    }
    a.parts = out.parts;
    if explain {
        a.decisions.extend(out.decisions);
    }
    a.stage = Stage::Parts;
    Ok(())
}

/// Facts about one source.
#[derive(Debug, Clone)]
struct Src {
    key: SourceKey,
    /// Kept notes (zero-length pitched notes and chord playback left out).
    count: usize,
    perc: Option<PercSource>,
    /// The program in effect at the source's first note.
    program: Option<ProgramEvent>,
    /// The kept notes' (on, off), sorted.
    spans: Vec<(u64, u64)>,
}

/// One staff of a part being built.
#[derive(Debug, Clone)]
struct Unit {
    track: u16,
    /// The main source first.
    sources: Vec<SourceKey>,
    perc: Option<PercSource>,
    /// The part's program change.
    program: Option<ProgramEvent>,
    /// The track's main staff: named after the track.
    is_main: bool,
}

impl Unit {
    fn main(&self) -> SourceKey {
        self.sources[0]
    }
}

/// A part being built.
#[derive(Debug, Clone)]
struct Draft {
    staves: Vec<Unit>,
    origin: PartOrigin,
    /// Made from channels: named after its channel.
    channel_part: bool,
    /// The track's only pitched staff: may join a neighbouring track (rule 5).
    whole: bool,
    /// How it came about, for `--explain`.
    how: String,
    /// Channels joined as an instrument change (counted as `program_changes`).
    changes: u32,
}

/// What the rules look up, indexed once: every lookup is logarithmic, so a file of 65,535
/// tracks stays fast.
struct Ctx<'a> {
    texts: Texts,
    /// Program changes by (track, channel), in tick order.
    by_track_ch: BTreeMap<(u16, u8), Vec<&'a ProgramEvent>>,
    /// Program changes by track, in the file's order.
    by_track: BTreeMap<u16, Vec<&'a ProgramEvent>>,
    /// Program changes by (port, channel), sorted by (track, tick).
    by_channel: BTreeMap<(u8, u8), Vec<&'a ProgramEvent>>,
    /// (port, channel) with an XG SFX kit bank (126).
    sfx: BTreeSet<(u8, u8)>,
    /// (port, channel) with pitch bends.
    bends: BTreeSet<(u8, u8)>,
    /// Ports with an MPE configuration.
    mpe_ports: BTreeSet<u8>,
}

/// How far [`Ctx::program_at`] looks through other tracks' program changes.
const PROGRAM_SEARCH: usize = 64;

impl<'a> Ctx<'a> {
    fn new(source: &'a Source) -> Ctx<'a> {
        let c = &source.conductor;
        let mut by_track_ch: BTreeMap<(u16, u8), Vec<&ProgramEvent>> = BTreeMap::new();
        let mut by_track: BTreeMap<u16, Vec<&ProgramEvent>> = BTreeMap::new();
        let mut by_channel: BTreeMap<(u8, u8), Vec<&ProgramEvent>> = BTreeMap::new();
        let mut sfx = BTreeSet::new();
        for p in &c.programs {
            by_track_ch.entry((p.track, p.ch)).or_default().push(p);
            by_track.entry(p.track).or_default().push(p);
            by_channel.entry((p.port, p.ch)).or_default().push(p);
            if p.bank_msb == Some(126) {
                sfx.insert((p.port, p.ch));
            }
        }
        for v in by_track_ch.values_mut() {
            v.sort_by_key(|p| p.tick);
        }
        for v in by_channel.values_mut() {
            v.sort_by_key(|p| (p.track, p.tick));
        }
        let ctl = &source.controllers;
        Ctx {
            texts: text::names(source),
            by_track_ch,
            by_track,
            by_channel,
            sfx,
            bends: ctl
                .pitch_bends
                .iter()
                .filter(|b| b.count > 0)
                .map(|b| (b.port, b.ch))
                .collect(),
            mpe_ports: ctl.mpe_masters.iter().map(|(port, _)| *port).collect(),
        }
    }

    /// The program change in effect for a source at `tick`: the last one of its own track on
    /// its channel at or before the tick, else its track's first on that channel, else the
    /// last at or before the tick of the nearest earlier track that set its port and channel
    /// (the second staff of a MuseScore piano), else of the nearest later one. A track's own
    /// program changes count on any port: MuseScore writes them before the track's port meta.
    fn program_at(&self, key: SourceKey, tick: u64) -> Option<&'a ProgramEvent> {
        if let Some(own) = self.by_track_ch.get(&(key.track, key.ch)) {
            let i = own.partition_point(|p| p.tick <= tick);
            return Some(if i > 0 { own[i - 1] } else { own[0] });
        }
        let v = self.by_channel.get(&(key.port, key.ch))?;
        let i = v.partition_point(|p| p.track < key.track);
        let before = v[..i].iter().rev().take(PROGRAM_SEARCH);
        let after = v[i..]
            .iter()
            .filter(|p| p.track != key.track)
            .take(PROGRAM_SEARCH);
        before.chain(after).find(|p| p.tick <= tick).copied()
    }

    /// The track's program changes in the file's order.
    fn track_programs(&self, track: u16) -> &[&'a ProgramEvent] {
        self.by_track.get(&track).map_or(&[], Vec::as_slice)
    }
}

/// S2 (module comment).
pub(crate) fn run(source: &Source) -> Result<PartsOut, ImportFailure> {
    let c = &source.conductor;
    let ctx = Ctx::new(source);
    let texts = &ctx.texts;

    // 1. sources
    let mut by_source: BTreeMap<SourceKey, Vec<&SrcNote>> = BTreeMap::new();
    for n in &source.notes {
        by_source.entry(n.source()).or_default().push(n);
    }
    let mut perc: BTreeMap<SourceKey, PercSource> = BTreeMap::new();
    for (key, notes) in &by_source {
        let keys: Vec<u8> = notes.iter().map(|n| n.key).collect();
        let first = notes.iter().map(|n| n.on).min().unwrap_or(0);
        let hints = drums::Hints {
            name: source_name(texts, *key),
            instrument: source_instrument(texts, *key),
            program: ctx.program_at(*key, first).map(|p| p.program),
            xg_sfx: ctx.sfx.contains(&(key.port, key.ch)),
        };
        if let Some(p) = drums::percussion_of(c, *key, hints, &keys) {
            perc.insert(*key, p);
        }
    }

    // 2. chord playback tracks (LilyPond's ChordNames)
    let mut dropped: Vec<(u32, DropReason)> = Vec::new();
    let mut by_track: BTreeMap<u16, Vec<&SrcNote>> = BTreeMap::new();
    for n in &source.notes {
        by_track.entry(n.track).or_default().push(n);
    }
    let mut chord_tracks: BTreeSet<u16> = BTreeSet::new();
    for (track, notes) in &by_track {
        let pitched = notes.iter().all(|n| !perc.contains_key(&n.source()));
        if pitched && is_chord_playback(texts, *track, notes, c.ppq) {
            chord_tracks.insert(*track);
        }
    }
    // LilyPond names a staff's track only when the staff has a name: a ChordNames track is
    // told from a staff by the named staves beside it; without any, the unnamed tracks of
    // chords are staves
    let named_staff = by_track.iter().any(|(track, notes)| {
        !chord_tracks.contains(track)
            && notes.iter().any(|n| !perc.contains_key(&n.source()))
            && texts
                .track(*track)
                .is_some_and(|t| t.name.as_deref().is_some_and(|n| !n.is_empty()))
    });
    if !named_staff {
        chord_tracks.clear();
    }
    for track in &chord_tracks {
        if let Some(notes) = by_track.get(track) {
            dropped.extend(notes.iter().map(|n| (n.id, DropReason::ChordPlayback)));
        }
    }

    // zero-length pitched notes; the kept count per source
    let mut srcs: BTreeMap<SourceKey, Src> = BTreeMap::new();
    for (key, notes) in &by_source {
        if chord_tracks.contains(&key.track) {
            continue;
        }
        let p = perc.get(key).copied();
        let mut spans = Vec::with_capacity(notes.len());
        for n in notes {
            if p.is_none() && n.off <= n.on {
                dropped.push((n.id, DropReason::ZeroLength));
            } else {
                spans.push((n.on, n.off));
            }
        }
        spans.sort_unstable();
        if let Some(&(first_on, _)) = spans.first() {
            srcs.insert(
                *key,
                Src {
                    key: *key,
                    count: spans.len(),
                    perc: p,
                    program: ctx.program_at(*key, first_on).copied(),
                    spans,
                },
            );
        }
    }
    dropped.sort_unstable_by_key(|(id, _)| *id);

    // 3./4. drafts per track
    let mut tracks: BTreeMap<u16, Vec<&Src>> = BTreeMap::new();
    for s in srcs.values() {
        tracks.entry(s.key.track).or_default().push(s);
    }
    let mut drafts: Vec<Draft> = Vec::new();
    for (track, list) in &tracks {
        if c.format == 0 {
            drafts.extend(channel_drafts(*track, list, texts));
        } else {
            drafts.extend(track_drafts(*track, list, &ctx));
        }
    }
    if c.format == 0 {
        // one part: the file's own; several: parts from channels
        let several = drafts.len() > 1;
        for d in &mut drafts {
            d.origin = if several {
                PartOrigin::FromChannels
            } else {
                PartOrigin::Track
            };
            d.channel_part = several;
        }
    }

    // 5. multi-staff parts
    if c.format != 0 {
        drafts = join_tracks(drafts, &ctx);
    }

    // 6. ids in the order of the first source
    drafts.sort_by_key(first_source);
    if drafts.len() > MAX_PARTS {
        return Err(ImportFailure::new(FailureCode::TooLarge, "too many parts"));
    }
    if drafts.is_empty() {
        return Err(ImportFailure::new(FailureCode::Empty, "no notes"));
    }

    let mut parts = Vec::with_capacity(drafts.len());
    let mut decisions = Vec::with_capacity(drafts.len());
    for (i, d) in drafts.iter().enumerate() {
        let pid = format!("P{}", i + 1);
        let (part, decision) = build_part(pid, d, texts);
        parts.push(part);
        decisions.push(decision);
    }
    let mut ignored = Vec::new();
    let changes: u32 = drafts.iter().map(|d| d.changes).sum();
    if changes > 0 {
        ignored.push((IgnoredKind::ProgramChanges, changes));
    }
    if !chord_tracks.is_empty() {
        ignored.push((
            IgnoredKind::ChordPlayback,
            u32::try_from(chord_tracks.len()).unwrap_or(u32::MAX),
        ));
    }
    ignored.sort_by_key(|(k, _)| *k);
    Ok(PartsOut {
        parts,
        dropped,
        ignored,
        decisions,
    })
}

fn first_source(d: &Draft) -> SourceKey {
    d.staves
        .iter()
        .flat_map(|u| u.sources.iter().copied())
        .min()
        .unwrap_or(SourceKey {
            track: u16::MAX,
            port: u8::MAX,
            ch: u8::MAX,
        })
}

/// The name of a source: its channel's own name, else its track's.
fn source_name(texts: &Texts, key: SourceKey) -> Option<&str> {
    let t = texts.track(key.track)?;
    t.channel_names
        .get(&key.ch)
        .or(t.name.as_ref())
        .map(String::as_str)
}

/// The instrument name of a source: its channel's own, else its track's.
fn source_instrument(texts: &Texts, key: SourceKey) -> Option<&str> {
    let t = texts.track(key.track)?;
    t.channel_instruments
        .get(&key.ch)
        .or(t.instrument.as_ref())
        .map(String::as_str)
}

/// Whether a program change of `track` is for the source `s` (the track's own changes count
/// on any port, as in [`Ctx::program_at`]).
fn own_program_for(p: &ProgramEvent, track: u16, s: &Src) -> bool {
    p.track == track && p.ch == s.key.ch
}

/// Rule 2: a LilyPond ChordNames track.
fn is_chord_playback(texts: &Texts, track: u16, notes: &[&SrcNote], ppq: u32) -> bool {
    if !texts.lilypond || notes.len() < 2 {
        return false;
    }
    if let Some(t) = texts.track(track) {
        if t.name.as_deref().is_some_and(|n| !n.is_empty()) || t.instrument.is_some() {
            return false;
        }
    }
    let window = u64::from(ppq / 4).max(1);
    let mut ons: Vec<u64> = notes.iter().map(|n| n.on).collect();
    ons.sort_unstable();
    let mut in_chords = 0usize;
    let mut i = 0;
    while i < ons.len() {
        let mut j = i + 1;
        while j < ons.len() && ons[j] - ons[i] < window {
            j += 1;
        }
        if j - i >= 2 {
            in_chords += j - i;
        }
        i = j;
    }
    in_chords * 4 >= ons.len() * 3
}

/// Whether a track's pitched channels are one MPE part (rule 3).
fn is_mpe(pitched: &[&Src], ctx: &Ctx<'_>) -> bool {
    if pitched.len() < 2 {
        return false;
    }
    if pitched.iter().any(|s| ctx.mpe_ports.contains(&s.key.port)) {
        return true;
    }
    let program = |s: &Src| s.program.map(|p| p.program);
    pitched.len() >= 4
        && pitched.iter().all(|s| program(s) == program(pitched[0]))
        && pitched
            .iter()
            .all(|s| ctx.bends.contains(&(s.key.port, s.key.ch)))
}

/// The program of a source for the sibling and keyboard tests (none: GM's default 0).
fn prog(s: &Src) -> u8 {
    s.program.map_or(0, |p| p.program)
}

/// Rule 3: the drafts of one track of a format 1 file.
fn track_drafts(track: u16, list: &[&Src], ctx: &Ctx<'_>) -> Vec<Draft> {
    let texts = &ctx.texts;
    let percs: Vec<&Src> = list.iter().copied().filter(|s| s.perc.is_some()).collect();
    let pitched: Vec<&Src> = list.iter().copied().filter(|s| s.perc.is_none()).collect();
    let several = list.len() > 1;
    let mut out = Vec::new();
    if is_mpe(&pitched, ctx) {
        out.push(Draft {
            staves: vec![Unit {
                track,
                sources: pitched.iter().map(|s| s.key).collect(),
                perc: None,
                program: head_program(track, &pitched, ctx),
                is_main: true,
            }],
            origin: if several {
                PartOrigin::FromChannels
            } else {
                PartOrigin::Track
            },
            channel_part: false,
            whole: false,
            how: format!("track {track} MPE over {} channels", pitched.len()),
            changes: 0,
        });
    } else if !pitched.is_empty() {
        let main = main_source(track, &pitched, ctx);
        let main_prog = prog(main);
        let (mut staff, rest): (Vec<&Src>, Vec<&Src>) = pitched
            .iter()
            .copied()
            .partition(|s| s.key == main.key || tables::is_sibling(main_prog, prog(s)));
        // a channel used only while the staff is silent is an instrument change of the part
        // (MuseScore's mid-staff instrument change: flute, then piccolo, on a new channel)
        let mut changes = 0u32;
        let mut others: Vec<&Src> = Vec::new();
        for s in rest {
            if alternates(&staff, s) {
                staff.push(s);
                changes += 1;
            } else {
                others.push(s);
            }
        }
        if others.len() > 2 {
            let units = pitched.iter().map(|s| unit_of(track, s, false)).collect();
            out.extend(pair_keyboards(
                track,
                units,
                texts,
                PartOrigin::FromChannels,
            ));
        } else {
            let mut sources: Vec<SourceKey> = vec![main.key];
            sources.extend(staff.iter().filter(|s| s.key != main.key).map(|s| s.key));
            let main_unit = Unit {
                track,
                sources,
                perc: None,
                program: head_program(track, &staff, ctx),
                is_main: true,
            };
            if others.is_empty() && percs.is_empty() {
                out.push(Draft {
                    staves: vec![main_unit],
                    origin: PartOrigin::Track,
                    channel_part: false,
                    whole: true,
                    how: if staff.len() > 1 {
                        format!(
                            "track {track} with {} sibling or alternating channels",
                            staff.len() - 1
                        )
                    } else {
                        format!("track {track}")
                    },
                    changes,
                });
            } else {
                let mut units = vec![main_unit];
                units.extend(others.iter().map(|s| unit_of(track, s, false)));
                units.sort_by_key(|u| u.sources.iter().min().copied());
                let mut ds = pair_keyboards(track, units, texts, PartOrigin::FromChannels);
                if let Some(d) = ds.iter_mut().find(|d| d.staves.iter().any(|u| u.is_main)) {
                    d.changes = changes;
                }
                out.extend(ds);
            }
        }
    }
    for s in percs {
        out.push(Draft {
            staves: vec![unit_of(track, s, !several)],
            origin: if several {
                PartOrigin::FromChannels
            } else {
                PartOrigin::Track
            },
            channel_part: several,
            whole: false,
            how: format!("track {track} percussion channel {}", s.key.ch + 1),
            changes: 0,
        });
    }
    if out.len() == 1 {
        // the track's channels make one part (two hands on two channels)
        out[0].origin = PartOrigin::Track;
        out[0].channel_part = false;
    }
    out
}

fn unit_of(track: u16, s: &Src, is_main: bool) -> Unit {
    Unit {
        track,
        sources: vec![s.key],
        perc: s.perc,
        program: s.program,
        is_main,
    }
}

/// Whether no note of `s` sounds while a note of `staff` sounds (touching ends allowed).
fn alternates(staff: &[&Src], s: &Src) -> bool {
    let mut busy: Vec<(u64, u64)> = staff.iter().flat_map(|x| x.spans.iter().copied()).collect();
    busy.sort_unstable();
    // the union of the staff's notes as disjoint intervals
    let mut union: Vec<(u64, u64)> = Vec::with_capacity(busy.len());
    for (on, off) in busy {
        match union.last_mut() {
            Some(last) if on < last.1 => last.1 = last.1.max(off),
            _ => union.push((on, off)),
        }
    }
    s.spans.iter().all(|&(on, off)| {
        // the last interval starting before this note's end
        let i = union.partition_point(|&(a, _)| a < off);
        i == 0 || union[i - 1].1 <= on
    })
}

/// The main source of a track's pitched channels (rule 3).
fn main_source<'s>(track: u16, pitched: &[&'s Src], ctx: &Ctx<'_>) -> &'s Src {
    let first_program = ctx
        .track_programs(track)
        .iter()
        .find(|p| pitched.iter().any(|s| own_program_for(p, track, s)));
    if let Some(p) = first_program {
        if let Some(s) = pitched.iter().find(|s| own_program_for(p, track, s)) {
            return s;
        }
    }
    pitched
        .iter()
        .copied()
        .max_by_key(|s| (s.count, std::cmp::Reverse(s.key)))
        .expect("a track with pitched sources")
}

/// Rule 7: the program change of a staff made of `staff` on `track`.
fn head_program(track: u16, staff: &[&Src], ctx: &Ctx<'_>) -> Option<ProgramEvent> {
    let own: Vec<&ProgramEvent> = ctx
        .track_programs(track)
        .iter()
        .copied()
        .filter(|p| staff.iter().any(|s| own_program_for(p, track, s)))
        .collect();
    own.iter()
        .find(|p| !tables::is_articulation(p.program))
        .or(own.first())
        .map(|p| **p)
        .or_else(|| staff.first().and_then(|s| s.program))
}

/// Rule 4 for a format 0 track: one draft per channel, consecutive keyboard channels of one
/// program joined.
fn channel_drafts(track: u16, list: &[&Src], texts: &Texts) -> Vec<Draft> {
    let units = list.iter().map(|s| unit_of(track, s, false)).collect();
    pair_keyboards(track, units, texts, PartOrigin::Track)
}

/// Rule 4: drafts of staves in channel order; two consecutive pitched staves with the same
/// keyboard program on one port form one part unless their channel names differ.
fn pair_keyboards(track: u16, units: Vec<Unit>, texts: &Texts, origin: PartOrigin) -> Vec<Draft> {
    let tt = texts.track(track);
    let channel_name = |u: &Unit| tt.and_then(|t| t.channel_names.get(&u.main().ch));
    let uprog = |u: &Unit| u.program.map_or(0, |p| p.program);
    let pairs = |a: &Unit, b: &Unit| {
        let names_agree = match (channel_name(a), channel_name(b)) {
            (Some(x), Some(y)) => stem(x) == stem(y),
            _ => true,
        };
        a.perc.is_none()
            && b.perc.is_none()
            && a.main().port == b.main().port
            && uprog(a) == uprog(b)
            && tables::is_keyboard(uprog(a))
            && names_agree
    };
    let mut out: Vec<Draft> = Vec::new();
    let mut it = units.into_iter().peekable();
    while let Some(u) = it.next() {
        let mut staves = vec![u];
        if let Some(next) = it.peek() {
            if pairs(&staves[0], next) {
                staves.push(it.next().expect("peeked"));
            }
        }
        let how = format!(
            "track {track} channel {}",
            staves
                .iter()
                .map(|u| (u.main().ch + 1).to_string())
                .collect::<Vec<_>>()
                .join(" and ")
        );
        let main = staves.iter().any(|u| u.is_main);
        out.push(Draft {
            staves,
            origin,
            channel_part: !main,
            whole: false,
            how,
            changes: 0,
        });
    }
    out
}

/// A name without a hand suffix, lower-cased.
fn stem(name: &str) -> String {
    match tables::split_hand(name) {
        Some((s, _)) => s,
        None => name.trim().to_lowercase(),
    }
}

/// A LilyPond track name `Context:Voice`: the context.
fn lilypond_context(name: &str) -> Option<&str> {
    let (ctx, voice) = name.split_once(':')?;
    let ident = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    (!ctx.is_empty() && ident(ctx) && ident(voice)).then_some(ctx)
}

/// Rule 5: consecutive single-staff tracks joined into multi-staff parts.
fn join_tracks(drafts: Vec<Draft>, ctx: &Ctx<'_>) -> Vec<Draft> {
    let texts = &ctx.texts;
    let own_program = |track: u16| !ctx.track_programs(track).is_empty();
    let mut out: Vec<Draft> = Vec::new();
    for d in drafts {
        if let Some(last) = out.last_mut() {
            if d.whole && (last.whole || last.origin == PartOrigin::TracksMerged) {
                if let Some(rule) = join_rule(last, &d, texts, &own_program) {
                    let track = d.staves[0].track;
                    last.staves.push(d.staves[0].clone());
                    last.origin = PartOrigin::TracksMerged;
                    last.how = format!("{} + track {track} (rule {rule})", last.how);
                    continue;
                }
            }
        }
        out.push(d);
    }
    out
}

/// Which rule (i, ii, iii) joins `next` to the part `last`, if any.
fn join_rule(
    last: &Draft,
    next: &Draft,
    texts: &Texts,
    own_program: &dyn Fn(u16) -> bool,
) -> Option<&'static str> {
    let prev = last.staves.last()?;
    let first = &last.staves[0];
    let unit = &next.staves[0];
    if prev.perc.is_some() || unit.perc.is_some() || unit.sources.len() != 1 {
        return None;
    }
    let name_of = |track: u16| texts.track(track).and_then(|t| t.name.as_deref());
    let hand_of = |track: u16| {
        name_of(track)
            .map(|n| lilypond_context(n).unwrap_or(n))
            .and_then(tables::split_hand)
            .map(|(_, h)| h)
    };
    let instr = |track: u16| texts.track(track).and_then(|t| t.instrument.as_deref());
    let head = first
        .program
        .map(|p| p.program)
        .or_else(|| instr(first.track).and_then(catalogue::program_of))
        .unwrap_or(0);
    let n = last.staves.len();
    let allowed =
        n < 2 || (n == 2 && tables::is_organ(head) && hand_of(unit.track) == Some(Hand::Pedal));
    if !allowed {
        return None;
    }
    let (a, b) = (prev.main(), unit.main());
    // (i) same port and channel, no program change of its own
    if a.port == b.port && a.ch == b.ch && !own_program(unit.track) {
        return Some("i");
    }
    // (ii) the same keyboard instrument name and LilyPond context stem
    if let (Some(ia), Some(ib)) = (instr(prev.track), instr(unit.track)) {
        let keyboard = catalogue::program_of(ia).is_some_and(tables::is_keyboard);
        let ctx = |track: u16| {
            name_of(track)
                .and_then(lilypond_context)
                .and_then(tables::split_hand)
        };
        if ia == ib && keyboard {
            if let (Some((sa, _)), Some((sb, _))) = (ctx(prev.track), ctx(unit.track)) {
                if sa == sb {
                    return Some("ii");
                }
            }
        }
    }
    // (iii) the same display name, a keyboard program first, none of its own later
    if let (Some(na), Some(nb)) = (name_of(prev.track), name_of(unit.track)) {
        let prog_a = prev.program.map(|p| p.program);
        if na.trim() == nb.trim()
            && !na.trim().is_empty()
            && prog_a.is_some_and(tables::is_keyboard)
            && !own_program(unit.track)
        {
            return Some("iii");
        }
    }
    None
}

/// Rules 8 and 9: the part record of a draft.
fn build_part(pid: String, d: &Draft, texts: &Texts) -> (SourcePart, Decision) {
    let unit = &d.staves[0];
    let main = unit.main();
    let tt = texts.track(unit.track);
    let program = unit.program.map(|p| p.program);
    let bank = unit
        .program
        .filter(|p| p.bank_msb.is_some() || p.bank_lsb.is_some())
        .map(|p| (p.bank_msb.unwrap_or(0), p.bank_lsb.unwrap_or(0)));
    // the name the part is known by in the file
    let own_name: Option<&str> = if d.channel_part {
        tt.and_then(|t| t.channel_names.get(&main.ch))
            .map(String::as_str)
    } else {
        tt.and_then(|t| t.channel_names.get(&main.ch).or(t.name.as_ref()))
            .map(String::as_str)
    };
    let instr_name: Option<&str> = tt.and_then(|t| {
        t.channel_instruments
            .get(&main.ch)
            .or(if d.channel_part {
                None
            } else {
                t.instrument.as_ref()
            })
            .map(String::as_str)
    });
    let context = own_name.and_then(lilypond_context).map(str::to_string);
    let recognise_name = own_name.filter(|n| lilypond_context(n).is_none());
    let recognise_name =
        recognise_name.map(|n| tables::without_hand(n).unwrap_or_else(|| n.to_string()));
    let recognise_name = recognise_name.as_deref();
    let (suggested, rule) = if unit.perc.is_some() {
        (catalogue::DRUMS, "percussion")
    } else {
        suggest(instr_name, recognise_name, program)
    };
    let label = catalogue::label(suggested);
    // a part of several staves is named without the first staff's hand ("Piano RH")
    let own_name = match own_name.map(|n| (n, tables::without_hand(n))) {
        Some((_, Some(stem))) if d.staves.len() > 1 => Some(stem),
        other => other.map(|(n, _)| n.to_string()),
    };
    let name = match own_name.as_deref() {
        Some(n) if lilypond_context(n).is_none() && !text::is_placeholder(n) => n.to_string(),
        Some(_) => label.clone(),
        None if d.channel_part => format!("{label} (ch {})", main.ch + 1),
        None => label.clone(),
    };
    let part = SourcePart {
        pid: pid.clone(),
        name,
        context,
        instr_name: instr_name.map(str::to_string),
        program,
        bank,
        percussion: unit.perc,
        suggested,
        origin: d.origin,
        staves: d
            .staves
            .iter()
            .map(|u| StaffSource {
                sources: u.sources.clone(),
            })
            .collect(),
    };
    let decision = Decision {
        stage: Stage::Parts,
        what: format!("part {pid}"),
        candidates: vec![Candidate {
            label: format!("{suggested} by rule {rule}; {}", d.how),
            score: 0,
        }],
        chosen: 0,
    };
    (part, decision)
}

/// Rule 8 for a pitched part: the catalogue name and the rule that chose it.
fn suggest(
    instr_name: Option<&str>,
    track_name: Option<&str>,
    program: Option<u8>,
) -> (&'static str, &'static str) {
    if let Some(n) = instr_name {
        let lower = n.trim().to_lowercase();
        if let Some(p) = catalogue::program_of(&lower) {
            return (catalogue::program_name(Some(p)), "1 (instrument name)");
        }
    }
    let named = track_name
        .and_then(catalogue::from_track_name)
        .filter(|n| *n != catalogue::DRUMS);
    match (program, named) {
        (None | Some(0), Some(n)) => (n, "2 (track name)"),
        (Some(p), Some(n)) => {
            let by_program = catalogue::program_name(Some(p));
            let confirms = catalogue::program_of(n).is_some_and(|q| tables::same_kind(q, p))
                || shares_word(track_name.unwrap_or(""), &catalogue::label(by_program))
                || (is_voice_range(track_name.unwrap_or("")) && matches!(p, 52..=54 | 85));
            if confirms {
                (by_program, "3 (program confirmed by the name)")
            } else {
                (n, "3 (track name over the program)")
            }
        }
        (Some(p), None) => (catalogue::program_name(Some(p)), "4 (program)"),
        (None, None) => ("acoustic grand", "5 (default)"),
    }
}

/// Words that carry no instrument (numbers, articles, brackets' contents like "1").
fn meaningful(w: &str) -> bool {
    w.len() > 1 && !w.chars().all(|c| c.is_ascii_digit())
}

fn shares_word(name: &str, label: &str) -> bool {
    let label_words: BTreeSet<String> = tables::words(label)
        .into_iter()
        .filter(|w| meaningful(w))
        .collect();
    tables::words(name)
        .iter()
        .any(|w| meaningful(w) && label_words.contains(w))
}

/// A choir voice range: soprano, alto, tenor, bass, baritone (and their usual spellings).
fn is_voice_range(name: &str) -> bool {
    const RANGES: &[&str] = &[
        "soprano",
        "sopran",
        "mezzo",
        "alto",
        "alt",
        "contralto",
        "tenor",
        "tenore",
        "bass",
        "basso",
        "baritone",
        "bariton",
        "s",
        "a",
        "t",
        "b",
    ];
    let ws = tables::words(name);
    !ws.is_empty()
        && ws
            .iter()
            .all(|w| RANGES.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::super::test_smf::{roland_checksum, Smf, Track};
    use super::*;

    fn source(bytes: &[u8]) -> Source {
        super::super::read_source(bytes).expect("readable")
    }

    fn parts(bytes: &[u8]) -> PartsOut {
        run(&source(bytes)).expect("parts")
    }

    /// (id, name, suggested, staves as lists of (track, channel 1-based))
    type Row = (String, String, &'static str, Vec<Vec<(u16, u8)>>);

    fn shape(out: &PartsOut) -> Vec<Row> {
        out.parts
            .iter()
            .map(|p| {
                (
                    p.pid.clone(),
                    p.name.clone(),
                    p.suggested,
                    p.staves
                        .iter()
                        .map(|s| s.sources.iter().map(|k| (k.track, k.ch + 1)).collect())
                        .collect(),
                )
            })
            .collect()
    }

    fn row(id: &str, name: &str, sug: &'static str, staves: &[&[(u16, u8)]]) -> Row {
        (
            id.into(),
            name.into(),
            sug,
            staves.iter().map(|s| s.to_vec()).collect(),
        )
    }

    /// A short melody on a channel.
    fn melody(t: Track, ch: u8, base: u8) -> Track {
        (0..4).fold(t, |t, i| t.note(i * 480, 480, ch, base + i as u8 * 2, 80))
    }

    #[test]
    fn musescore_two_track_piano_and_conductor_on_the_first_track() {
        let bytes = Smf::format1(480)
            .track(melody(
                Track::new().bpm(0, 100).name(0, "Flute").program(0, 0, 73),
                0,
                72,
            ))
            .track(melody(
                Track::new().name(0, "Piano").program(0, 1, 0),
                1,
                64,
            ))
            .track(melody(Track::new().name(0, "Piano"), 1, 40))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(
            shape(&out),
            vec![
                row("P1", "Flute", "flute", &[&[(0, 1)]]),
                row("P2", "Piano", "acoustic grand", &[&[(1, 2)], &[(2, 2)]]),
            ]
        );
        assert_eq!(out.parts[1].origin, PartOrigin::TracksMerged);
        assert_eq!(out.parts[0].origin, PartOrigin::Track);
    }

    #[test]
    fn musescore_program_before_the_port_meta_and_a_chord_channel() {
        // the piano's first track also plays the chord symbols on a second channel of the
        // same program; the double bass writes its program before its port meta
        let mut piano = Track::new()
            .port(0, 0)
            .name(0, "Piano")
            .program(0, 3, 0)
            .program(0, 4, 0);
        for i in 0..4u64 {
            for k in [48u8, 52, 55] {
                piano = piano.note(i * 480, 480, 4, k, 60);
            }
        }
        let bytes = Smf::format1(480)
            .track(melody(piano, 3, 64))
            .track(melody(Track::new().port(0, 0).name(0, "Piano"), 3, 50))
            .track(melody(
                Track::new()
                    .name(0, "Double Bass")
                    .program(0, 3, 43)
                    .port(0, 1)
                    .program(0, 5, 32),
                3,
                36,
            ))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(
            shape(&out),
            vec![
                row(
                    "P1",
                    "Piano",
                    "acoustic grand",
                    &[&[(0, 4), (0, 5)], &[(1, 4)]]
                ),
                row("P2", "Double Bass", "contrabass", &[&[(2, 4)]]),
            ]
        );
        assert_eq!(out.parts[1].program, Some(43));
        assert_eq!(out.parts[1].staves[0].sources[0].port, 1);
    }

    #[test]
    fn musescore_piano_on_two_channels() {
        let bytes = Smf::format1(480)
            .track(Track::new())
            .track(melody(
                Track::new().name(0, "Piano").program(0, 0, 0),
                0,
                64,
            ))
            .track(melody(Track::new().name(0, "Piano"), 1, 40))
            .bytes();
        assert_eq!(
            shape(&parts(&bytes)),
            vec![row(
                "P1",
                "Piano",
                "acoustic grand",
                &[&[(1, 1)], &[(2, 2)]]
            )]
        );
    }

    #[test]
    fn lilypond_upper_and_lower_staves_and_context_names() {
        let lily = |upper: &str, lower: &str| {
            Smf::format1(384)
                .track(
                    Track::new()
                        .name(0, "Sonata")
                        .text(0, "creator: ")
                        .text(0, "LilyPond 2.26.0"),
                )
                .track(melody(
                    Track::new()
                        .name(0, "cello:")
                        .instrument(0, "cello")
                        .program(0, 0, 42),
                    0,
                    48,
                ))
                .track(melody(
                    Track::new()
                        .name(0, upper)
                        .instrument(0, "acoustic grand")
                        .program(0, 1, 0),
                    1,
                    64,
                ))
                .track(melody(
                    Track::new()
                        .name(0, lower)
                        .instrument(0, "acoustic grand")
                        .program(0, 2, 0),
                    2,
                    40,
                ))
                .bytes()
        };
        for (upper, lower) in [
            ("pianoUpper:", "pianoLower:"),
            ("pianoUpper:pianoUpper", "pianoLower:pianoLower"),
            ("pianoUpper:pianoUpper", "pianoLower:"),
        ] {
            let out = parts(&lily(upper, lower));
            assert_eq!(
                shape(&out),
                vec![
                    row("P1", "Cello", "cello", &[&[(1, 1)]]),
                    row("P2", "Piano", "acoustic grand", &[&[(2, 2)], &[(3, 3)]]),
                ],
                "{upper} {lower}"
            );
            assert_eq!(out.parts[1].context.as_deref(), Some("pianoUpper"));
            assert_eq!(out.parts[1].instr_name.as_deref(), Some("acoustic grand"));
        }
        // two pianos without hand suffixes stay two parts
        let out = parts(&lily("pianoI:", "pianoII:"));
        assert_eq!(out.parts.len(), 3);
    }

    #[test]
    fn a_chordnames_track_is_no_part() {
        let mut chords = Track::new();
        for i in 0..4u64 {
            for k in [48u8, 52, 55] {
                chords = chords.note(i * 384, 384, 1, k + i as u8, 80);
            }
        }
        let bytes = Smf::format1(384)
            .track(Track::new().name(0, "Song").text(0, "creator: "))
            .track(chords)
            .track(melody(
                Track::new().name(0, "flute:").instrument(0, "flute"),
                0,
                72,
            ))
            .bytes();
        let src = source(&bytes);
        let out = run(&src).unwrap();
        assert_eq!(shape(&out), vec![row("P1", "Flute", "flute", &[&[(2, 1)]])]);
        assert_eq!(out.dropped.len(), 12);
        assert!(out
            .dropped
            .iter()
            .all(|(_, r)| *r == DropReason::ChordPlayback));
        assert_eq!(out.ignored, vec![(IgnoredKind::ChordPlayback, 1)]);
        // without LilyPond's creator text the same track is a part
        let bytes = Smf::format1(384)
            .track(Track::new().name(0, "Song"))
            .track({
                let mut t = Track::new();
                for i in 0..4u64 {
                    for k in [48u8, 52, 55] {
                        t = t.note(i * 384, 384, 1, k, 80);
                    }
                }
                t
            })
            .bytes();
        assert_eq!(parts(&bytes).parts.len(), 1);
        // LilyPond's track of an unnamed staff of chords, with no named staff beside it: a
        // staff (dropping it would leave nothing)
        let bytes = Smf::format1(384)
            .track(Track::new().name(0, "Song").text(0, "creator: "))
            .track({
                let mut t = Track::new();
                for i in 0..4u64 {
                    for k in [48u8, 52, 55] {
                        t = t.note(i * 384, 384, 0, k, 80);
                    }
                }
                t
            })
            .bytes();
        let out = parts(&bytes);
        assert_eq!(out.parts.len(), 1);
        assert!(out.dropped.is_empty());
    }

    #[test]
    fn ports_keep_reused_channels_apart() {
        let bytes = Smf::format1(480)
            .track(melody(
                Track::new().port(0, 0).name(0, "Piano").program(0, 3, 0),
                3,
                60,
            ))
            .track(melody(
                Track::new()
                    .port(0, 1)
                    .name(0, "Double Bass")
                    .program(0, 3, 32),
                3,
                36,
            ))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(
            shape(&out),
            vec![
                row("P1", "Piano", "acoustic grand", &[&[(0, 4)]]),
                row("P2", "Double Bass", "acoustic bass", &[&[(1, 4)]]),
            ]
        );
        assert_eq!(out.parts[1].staves[0].sources[0].port, 1);
    }

    #[test]
    fn format0_with_sixteen_channels() {
        let mut t = Track::new();
        for ch in 0..16u8 {
            if ch != 9 {
                t = t.program(0, ch, ch * 8);
            }
            t = t.note(0, 480, ch, 40 + ch, 80);
        }
        let out = parts(&Smf::format0(480).track(t).bytes());
        assert_eq!(out.parts.len(), 16);
        assert!(out
            .parts
            .iter()
            .all(|p| p.origin == PartOrigin::FromChannels));
        assert_eq!(out.parts[9].percussion, Some(PercSource::Channel10));
        assert_eq!(out.parts[9].suggested, catalogue::DRUMS);
        assert_eq!(out.parts[1].suggested, "celesta");
        assert_eq!(out.parts[1].name, "Celesta (ch 2)");
        assert_eq!(out.parts[0].pid, "P1");
        assert_eq!(out.parts[15].pid, "P16");
    }

    #[test]
    fn format0_piano_on_channels_one_and_two() {
        let t = melody(
            melody(Track::new().program(0, 0, 0).program(0, 1, 0), 0, 64),
            1,
            40,
        );
        let out = parts(&Smf::format0(480).track(t).bytes());
        assert_eq!(
            shape(&out),
            vec![row(
                "P1",
                "Piano",
                "acoustic grand",
                &[&[(0, 1)], &[(0, 2)]]
            )]
        );
        // a violin between them: no keyboard pair
        let t = melody(
            melody(
                melody(
                    Track::new()
                        .program(0, 0, 0)
                        .program(0, 1, 40)
                        .program(0, 2, 0),
                    0,
                    64,
                ),
                1,
                70,
            ),
            2,
            40,
        );
        let out = parts(&Smf::format0(480).track(t).bytes());
        assert_eq!(out.parts.len(), 3);
        assert_eq!(out.parts[1].name, "Violin (ch 2)");
        // channel names that differ keep them apart; hand suffixes join them
        let named = |a: &str, b: &str| {
            let t = Track::new()
                .channel_prefix(0, 0)
                .name(0, a)
                .channel_prefix(0, 1)
                .name(0, b)
                .program(0, 0, 0)
                .program(0, 1, 0);
            Smf::format0(480)
                .track(melody(melody(t, 0, 64), 1, 40))
                .bytes()
        };
        assert_eq!(parts(&named("Piano RH", "Piano LH")).parts.len(), 1);
        assert_eq!(parts(&named("Piano RH", "Piano LH")).parts[0].name, "Piano");
        assert_eq!(parts(&named("Piano", "Rhodes")).parts.len(), 2);
    }

    #[test]
    fn one_track_with_all_channels_follows_the_format0_rule() {
        let mut t = Track::new().name(0, "Everything");
        for ch in 0..6u8 {
            t = t.program(0, ch, [0, 0, 40, 41, 42, 73][usize::from(ch)]);
            t = melody(t, ch, 50 + ch * 3);
        }
        let out = parts(&Smf::format1(480).track(Track::new()).track(t).bytes());
        // channels 1+2 are a piano pair, the rest one part each
        assert_eq!(out.parts.len(), 5);
        assert_eq!(out.parts[0].staves.len(), 2);
        assert!(out
            .parts
            .iter()
            .all(|p| p.origin == PartOrigin::FromChannels));
        assert_eq!(out.parts[1].name, "Violin (ch 3)");
    }

    #[test]
    fn articulation_channels_stay_in_the_staff() {
        // contrabass with a pizzicato channel; MuseScore writes all programs first
        let bytes = Smf::format1(480)
            .track(melody(
                melody(
                    Track::new()
                        .name(0, "Contrabass")
                        .program(0, 1, 43)
                        .program(0, 10, 32)
                        .program(0, 13, 45),
                    1,
                    36,
                ),
                13,
                40,
            ))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(
            shape(&out),
            vec![row("P1", "Contrabass", "contrabass", &[&[(0, 2), (0, 14)]])]
        );
        // the violin's pizzicato channel has most notes: still a violin
        let t = Track::new()
            .name(0, "Violin")
            .program(0, 0, 40)
            .program(0, 1, 45)
            .program(0, 2, 44)
            .note(0, 480, 0, 67, 80);
        let bytes = Smf::format1(480).track(melody(t, 1, 70)).bytes();
        let out = parts(&bytes);
        assert_eq!(
            shape(&out),
            vec![row("P1", "Violin", "violin", &[&[(0, 1), (0, 2)]])]
        );
        assert_eq!(out.parts[0].program, Some(40));
        // a track with a non-sibling channel: two parts
        let t = melody(
            melody(
                Track::new()
                    .name(0, "Sax")
                    .program(0, 0, 66)
                    .program(0, 1, 0),
                0,
                60,
            ),
            1,
            48,
        );
        let out = parts(&Smf::format1(480).track(t).bytes());
        assert_eq!(
            shape(&out),
            vec![
                row("P1", "Sax", "tenor sax", &[&[(0, 1)]]),
                row("P2", "Piano (ch 2)", "acoustic grand", &[&[(0, 2)]]),
            ]
        );
        assert!(out
            .parts
            .iter()
            .all(|p| p.origin == PartOrigin::FromChannels));
    }

    #[test]
    fn an_instrument_change_on_a_new_channel_stays_in_the_part() {
        // MuseScore: flute for two bars, then piccolo on its own channel, then flute again
        let t = Track::new()
            .name(0, "Flute")
            .program(0, 0, 73)
            .program(0, 1, 72)
            .note(0, 960, 0, 74, 80)
            .note(960, 960, 0, 76, 80)
            .note(1920, 480, 1, 90, 80)
            .note(2400, 480, 1, 91, 80)
            .note(2880, 960, 0, 77, 80);
        let out = parts(&Smf::format1(480).track(t).bytes());
        assert_eq!(
            shape(&out),
            vec![row("P1", "Flute", "flute", &[&[(0, 1), (0, 2)]])]
        );
        assert_eq!(out.parts[0].origin, PartOrigin::Track);
        assert_eq!(out.ignored, vec![(IgnoredKind::ProgramChanges, 1)]);
        // touching but overlapping by one tick: two parts
        let t = Track::new()
            .name(0, "Flute")
            .program(0, 0, 73)
            .program(0, 1, 72)
            .note(0, 961, 0, 74, 80)
            .note(960, 960, 1, 90, 80);
        assert_eq!(parts(&Smf::format1(480).track(t).bytes()).parts.len(), 2);
    }

    #[test]
    fn mpe_is_one_part() {
        // one program rotated over channels 2-5, each note on its own bent channel
        let mut t = Track::new().name(0, "Seaboard");
        for (i, ch) in (1..5u8).enumerate() {
            t = t.program(0, ch, 80).bend(i as u64 * 480 + 10, ch, 9000);
            t = t.note(i as u64 * 480, 480, ch, 60 + i as u8, 80);
        }
        let out = parts(&Smf::format1(480).track(t).bytes());
        assert_eq!(out.parts.len(), 1);
        assert_eq!(out.parts[0].staves[0].sources.len(), 4);
        assert_eq!(out.parts[0].suggested, "lead 1 (square)");
        // without bends: channels of one program in one track, still one part
        let mut t = Track::new();
        for ch in 1..5u8 {
            t = t.program(0, ch, 80).note(0, 480, ch, 60 + ch, 80);
        }
        let out = parts(&Smf::format1(480).track(t).bytes());
        assert_eq!(out.parts.len(), 1);
        assert_eq!(out.parts[0].staves[0].sources.len(), 4);
        // different programs without bends: four parts (the format 0 rule)
        let mut t = Track::new();
        for ch in 1..5u8 {
            t = t.program(0, ch, 70 + ch).note(0, 480, ch, 60 + ch, 80);
        }
        assert_eq!(parts(&Smf::format1(480).track(t).bytes()).parts.len(), 4);
        // an MPE configuration message (RPN 6 on master channel 1)
        let mut t = Track::new()
            .cc(0, 0, 101, 0)
            .cc(0, 0, 100, 6)
            .cc(0, 0, 6, 15);
        for ch in 1..3u8 {
            t = t.note(0, 480, ch, 60 + ch, 80);
        }
        assert_eq!(parts(&Smf::format1(480).track(t).bytes()).parts.len(), 1);
    }

    #[test]
    fn drums_by_name_on_another_channel_and_by_kit() {
        let beat = |t: Track, ch: u8| {
            (0..8u64).fold(t, |t, i| {
                t.note(i * 240, 60, ch, [36, 42, 38, 42][i as usize % 4], 90)
            })
        };
        let bytes = Smf::format1(480)
            .track(beat(Track::new().name(0, "Drums"), 0))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(out.parts[0].percussion, Some(PercSource::Guessed));
        assert_eq!(
            (out.parts[0].suggested, out.parts[0].name.as_str()),
            (catalogue::DRUMS, "Drums")
        );
        // XG drum kit: bank 127
        let bytes = Smf::format1(480)
            .track(beat(Track::new().bank(0, 3, 127, 0).program(0, 3, 0), 3))
            .bytes();
        assert_eq!(
            parts(&bytes).parts[0].percussion,
            Some(PercSource::XgDrumKit)
        );
        let bytes = Smf::format1(480)
            .track(beat(Track::new().bank(0, 3, 126, 0).program(0, 3, 0), 3))
            .bytes();
        assert_eq!(
            parts(&bytes).parts[0].percussion,
            Some(PercSource::XgSfxKit)
        );
        // GS: "use for rhythm part" on part 2 (channel 2)
        let mut msg = vec![0x41, 0x10, 0x42, 0x12, 0x40, 0x12, 0x15, 0x01];
        msg.push(roland_checksum(&msg[4..]));
        msg.push(0xF7);
        let bytes = Smf::format1(480)
            .track(beat(Track::new().sysex(0, &msg), 1))
            .bytes();
        assert_eq!(
            parts(&bytes).parts[0].percussion,
            Some(PercSource::GsRhythm)
        );
        // drum notes of zero length stay
        let bytes = Smf::format1(480)
            .track(Track::new().note(0, 0, 9, 36, 90).note(480, 0, 9, 38, 90))
            .bytes();
        let out = parts(&bytes);
        assert!(out.dropped.is_empty());
        assert_eq!(out.parts[0].percussion, Some(PercSource::Channel10));
        // a drum channel inside a pitched track becomes its own part
        let t = beat(
            melody(Track::new().name(0, "Band").program(0, 1, 33), 1, 40),
            9,
        );
        let out = parts(&Smf::format0(480).track(t).bytes());
        assert_eq!(out.parts.len(), 2);
        assert_eq!(out.parts[0].suggested, "electric bass (finger)");
        assert_eq!(out.parts[1].suggested, catalogue::DRUMS);
    }

    #[test]
    fn zero_length_pitched_notes_are_dropped() {
        let bytes = Smf::format1(480)
            .track(
                Track::new()
                    .name(0, "Flute")
                    .program(0, 0, 73)
                    .note(0, 0, 0, 72, 80)
                    .note(0, 480, 0, 74, 80),
            )
            .track(Track::new().name(0, "Ghost").note(0, 0, 1, 60, 80))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(out.parts.len(), 1);
        assert_eq!(
            out.dropped,
            vec![(0, DropReason::ZeroLength), (2, DropReason::ZeroLength)]
        );
        // nothing left: empty
        let bytes = Smf::format1(480)
            .track(Track::new().note(0, 0, 0, 60, 80))
            .bytes();
        assert_eq!(run(&source(&bytes)).unwrap_err().code, FailureCode::Empty);
    }

    #[test]
    fn sixty_five_parts_are_too_large() {
        let file = |n: u64| {
            let mut smf = Smf::format1(480);
            for i in 0..n {
                let t = Track::new()
                    .port(0, (i / 16) as u8)
                    .name(0, &format!("Part {}", i + 1))
                    .note(i, 10, (i % 16) as u8, 60, 80);
                smf = smf.track(t);
            }
            smf.bytes()
        };
        let err = run(&source(&file(65))).unwrap_err();
        assert_eq!(err.code, FailureCode::TooLarge);
        assert_eq!(run(&source(&file(64))).unwrap().parts.len(), 64);
    }

    #[test]
    fn instrument_rules() {
        // 1: the instrument name
        assert_eq!(suggest(Some("cello"), Some("whatever"), Some(0)).0, "cello");
        assert_eq!(suggest(Some("Choir Aahs"), None, None).0, "choir aahs");
        // 2: program 0 or none with a recognised name (the fixture named_track)
        assert_eq!(suggest(None, Some("Clarinet"), Some(0)).0, "clarinet");
        assert_eq!(suggest(None, Some("Clarinet"), None).0, "clarinet");
        // 3: the program when the name confirms its kind
        assert_eq!(
            suggest(None, Some("Clean Guitar"), Some(27)).0,
            "electric guitar (clean)"
        );
        assert_eq!(
            suggest(None, Some("Bass"), Some(33)).0,
            "electric bass (finger)"
        );
        assert_eq!(suggest(None, Some("Bass"), Some(52)).0, "choir aahs");
        assert_eq!(
            suggest(None, Some("Violins"), Some(48)).0,
            "string ensemble 1"
        );
        assert_eq!(suggest(None, Some("Organ"), Some(18)).0, "rock organ");
        assert_eq!(
            suggest(None, Some("Electric Guitar"), Some(29)).0,
            "overdriven guitar"
        );
        // 3: the name when it names another kind
        assert_eq!(suggest(None, Some("Clarinet"), Some(40)).0, "clarinet");
        // 4 and 5
        assert_eq!(suggest(None, Some("Melody"), Some(73)).0, "flute");
        assert_eq!(suggest(None, None, None).0, "acoustic grand");
        assert_eq!(
            suggest(None, Some("Tenor Saxophone"), Some(66)).0,
            "tenor sax"
        );
    }

    #[test]
    fn display_names() {
        let bytes = Smf::format1(480)
            .track(Track::new())
            .track(melody(
                Track::new().name(0, "Track 2").program(0, 0, 40),
                0,
                67,
            ))
            .track(melody(Track::new().program(0, 1, 42), 1, 48))
            .track(melody(
                Track::new().name(0, "violinI:").instrument(0, "violin"),
                2,
                70,
            ))
            .bytes();
        let names: Vec<String> = parts(&bytes).parts.iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, vec!["Violin", "Cello", "Violin"]);
    }

    #[test]
    fn the_midi_fixtures() {
        let read = |name: &str| {
            let path = format!("{}/tests/fixtures/{name}.mid", env!("CARGO_MANIFEST_DIR"));
            std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
        };
        let (named, waltz, trio) = (
            read("named_track"),
            read("piano_waltz"),
            read("trio_meter_change"),
        );
        let names = |bytes: &[u8]| -> Vec<(String, &'static str, usize)> {
            parts(bytes)
                .parts
                .iter()
                .map(|p| (p.name.clone(), p.suggested, p.staves.len()))
                .collect()
        };
        assert_eq!(names(&named), vec![("Clarinet".into(), "clarinet", 1)]);
        assert_eq!(names(&waltz), vec![("Piano".into(), "acoustic grand", 1)]);
        assert_eq!(
            names(&trio),
            vec![
                ("Flute".into(), "flute", 1),
                ("Cello".into(), "cello", 1),
                ("Drums".into(), "drums", 1)
            ]
        );
    }

    #[test]
    fn the_edge_layouts() {
        // two tracks on one channel without programs (a DAW's piano)
        let two = |a: Option<&str>, b: Option<&str>| {
            let t1 = a.map_or(Track::new(), |n| Track::new().name(0, n));
            let t2 = b.map_or(Track::new(), |n| Track::new().name(0, n));
            Smf::format1(480)
                .track(Track::new())
                .track(melody(t1, 0, 64))
                .track(melody(t2, 0, 40))
                .bytes()
        };
        let out = parts(&two(None, None));
        assert_eq!(
            shape(&out),
            vec![row(
                "P1",
                "Piano",
                "acoustic grand",
                &[&[(1, 1)], &[(2, 1)]]
            )]
        );
        let out = parts(&two(Some("Right hand"), Some("Left hand")));
        assert_eq!(out.parts.len(), 1);
        assert_eq!(out.parts[0].staves.len(), 2);
        // two unnamed piano tracks on two channels: two parts (MuseScore's unnamed parts)
        let bytes = Smf::format1(480)
            .track(Track::new())
            .track(melody(Track::new().name(0, "").program(0, 0, 0), 0, 72))
            .track(melody(Track::new().name(0, "").program(0, 1, 0), 1, 43))
            .bytes();
        assert_eq!(parts(&bytes).parts.len(), 2);
        // two named pianos stay apart too
        let bytes = Smf::format1(480)
            .track(melody(
                Track::new().name(0, "Piano I").program(0, 0, 0),
                0,
                72,
            ))
            .track(melody(
                Track::new().name(0, "Piano II").program(0, 1, 0),
                1,
                43,
            ))
            .bytes();
        assert_eq!(parts(&bytes).parts.len(), 2);
        // a third track on the channel is a new part
        let bytes = Smf::format1(480)
            .track(melody(Track::new(), 0, 64))
            .track(melody(Track::new(), 0, 52))
            .track(melody(Track::new(), 0, 40))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(
            out.parts.iter().map(|p| p.staves.len()).collect::<Vec<_>>(),
            vec![2, 1]
        );
    }

    #[test]
    fn an_organ_takes_a_pedal_track() {
        let bytes = Smf::format1(384)
            .track(Track::new().text(0, "creator: "))
            .track(melody(
                Track::new()
                    .name(0, "organUpper:")
                    .instrument(0, "church organ"),
                0,
                64,
            ))
            .track(melody(
                Track::new()
                    .name(0, "organLower:")
                    .instrument(0, "church organ"),
                1,
                52,
            ))
            .track(melody(
                Track::new()
                    .name(0, "organPedal:")
                    .instrument(0, "church organ"),
                2,
                36,
            ))
            .bytes();
        let out = parts(&bytes);
        assert_eq!(out.parts.len(), 1);
        assert_eq!(out.parts[0].staves.len(), 3);
        assert_eq!(out.parts[0].suggested, "church organ");
        // a piano never takes a third staff
        let bytes = Smf::format1(384)
            .track(Track::new().text(0, "creator: "))
            .track(melody(
                Track::new()
                    .name(0, "pianoUpper:")
                    .instrument(0, "acoustic grand"),
                0,
                64,
            ))
            .track(melody(
                Track::new()
                    .name(0, "pianoLower:")
                    .instrument(0, "acoustic grand"),
                1,
                52,
            ))
            .track(melody(
                Track::new()
                    .name(0, "pianoPedal:")
                    .instrument(0, "acoustic grand"),
                2,
                36,
            ))
            .bytes();
        assert_eq!(parts(&bytes).parts.len(), 2);
    }

    #[test]
    fn apply_fills_the_analysis() {
        let mut chords = Track::new();
        for k in [48u8, 52, 55] {
            chords = chords.note(0, 384, 1, k, 80);
        }
        let bytes = Smf::format1(384)
            .track(Track::new().text(0, "creator: "))
            .track(chords)
            .track(melody(
                Track::new()
                    .name(0, "flute:")
                    .instrument(0, "flute")
                    .note(0, 0, 0, 90, 80),
                0,
                72,
            ))
            .bytes();
        let mut a = Analysis::after_read(source(&bytes));
        apply(&mut a, true).unwrap();
        assert_eq!(a.stage, Stage::Parts);
        assert_eq!(a.parts.len(), 1);
        assert_eq!(a.decisions.len(), 1);
        let dropped = a
            .note_map
            .iter()
            .filter(|f| matches!(f, NoteFate::Dropped(_)))
            .count();
        assert_eq!(dropped, 4);
        assert!(a
            .note_map
            .contains(&NoteFate::Dropped(DropReason::ZeroLength)));
        assert!(a
            .source
            .conductor
            .ignored
            .contains(&(IgnoredKind::ChordPlayback, 1)));
    }

    #[test]
    fn ids_follow_the_first_source_and_do_not_depend_on_anything_else() {
        let bytes = Smf::format1(480)
            .track(melody(Track::new().name(0, "B").program(0, 5, 0), 5, 60))
            .track(melody(Track::new().name(0, "A").program(0, 2, 40), 2, 70))
            .bytes();
        let a = parts(&bytes);
        let b = parts(&bytes);
        assert_eq!(a, b);
        assert_eq!(
            a.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            vec!["B", "A"]
        );
    }
}
