//! S15, emit, and the placement half of S14 (lyrics on notes).
//!
//! Input: the analysis after S11 and what the stages decided besides it ([`super::Run`]).
//! Output: the builder's [`PartData`] (measures, attributes, `plain` directions, the `Ev`
//! arena), the [`Report`], and the header; `mod.rs` hands them to
//! `read::build_result`.
//!
//! - **Measures**: one per bar of S5 in every part, `length` the bar's length (a pickup or an
//!   irregular bar is shorter; the builder writes `\partial` and the irregular `\time`).
//!   `Time` at the first bar and where the meter changes; `Key` per staff from S6 (a file
//!   staff split by S9 gives its key to both hands; percussion has none); `Clef` per staff
//!   from S9 at the bars where it changes.
//! - **Events** per staff and voice from S12's pieces: notes (heads with sounding pitch, drum
//!   token, ties where a note sounds on), rests (voice 1 everywhere, voice 2 inside its rest
//!   spans; an empty bar of voice 1 under a busy voice 2 is `R`), tuplet fields, posts on the
//!   first piece of a note (trill, mordent, prall, turn, arpeggio; staccato with `short_ok`
//!   when the note is one piece), tremolos on every piece of the carrier longer than its
//!   strokes, fermatas from tempo dips on the event of voice 1 of every staff starting at the
//!   dip (else sounding there), lyrics on the first piece. Grace notes are written sixteenths,
//!   eighths when they sound at least an eighth of a quarter, slashed below
//!   `Params::grace_slash_ms`, one event per grace onset (a grace chord), before their main
//!   note. An unmapped percussion key is written `sn` (`percussion_unmapped`), as the MusicXML
//!   path does.
//! - **Directions** in the first part: tempo marks (`Plain::Tempo`, with their own unit),
//!   `rit.` / `accel.` words on its first staff, markers (`Plain::Mark`).
//! - **Lyrics** (S14 placement): a syllable at a note onset of its track (a lyric-only track
//!   belongs to the note track `text::lyric_tracks` finds) goes on the voice-1 note there (the
//!   lowest voice, the highest key); off any onset, on the next note within a beat, else it is
//!   dropped (`midi_not_imported` "lyrics without notes"). A second syllable on one note is
//!   the next verse, at most [`crate::MIDI_MAX_VERSES`].
//! - **Report**: every count from the note map or the stage records, never
//!   estimated; bars as measure indexes the builder relabels.

use std::collections::{BTreeMap, BTreeSet};

use ariolos_score::model::{Base, GraceKind, Post};

use super::model::{
    Analysis, Bar, DropReason, FileSituation, IgnoredKind, KeyAt, Mode, NoteFate, Ornament,
    PartOrigin, PercSource, QNote, SourceKey,
};
use super::notate::{bar_pieces, BarPlace, Piece};
use super::staff::{bar_index, Clef};
use super::tempo::{position, tick_position, Clock};
use super::text;
use super::Run;
use crate::num::Q;
use crate::report::{BarLabel, Report};
use crate::tables::drum_key;
use crate::types::{
    Attr, AttrValue, Ev, EvKind, Head, Lyric, MeasureData, PartData, Plain, TimeSig, Written,
};
use crate::MIDI_MAX_VERSES;

/// The token an unmapped percussion key is written with (the MusicXML path's choice).
pub(crate) const UNMAPPED_DRUM: &str = "sn";

/// The measure index of a position (the last bar starting at or before it).
fn bar_of(bars: &[Bar], pos: Q) -> usize {
    bar_index(bars, pos)
}

fn bar_label(bars: &[Bar], pos: Q) -> Option<BarLabel> {
    (!bars.is_empty()).then(|| BarLabel::Index(bar_of(bars, pos)))
}

/// The time signature attribute of a bar's meter.
fn time_attr(bar: &Bar) -> Attr {
    Attr {
        pos: Q::ZERO,
        staff: None,
        value: AttrValue::Time(TimeSig {
            total: bar.time.bar_len(),
            spec: Some((vec![i64::from(bar.time.num)], i64::from(bar.time.den))),
            symbol: None,
        }),
        transpose: None,
    }
}

fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Major => "major",
        Mode::Minor => "minor",
    }
}

/// The post of an ornament sign (LilyPond's names, as the MusicXML path writes them).
fn ornament_post(o: Ornament) -> Option<Post> {
    let art = |name: &str| Post::Articulation {
        name: name.to_string(),
        dir: None,
    };
    match o {
        Ornament::Trill => Some(art("trill")),
        Ornament::Mordent => Some(art("mordent")),
        Ornament::Prall => Some(art("prall")),
        Ornament::Turn => Some(art("turn")),
        Ornament::Arpeggio => Some(Post::Command {
            name: "arpeggio".to_string(),
            dir: None,
        }),
        Ornament::Tremolo { .. } => None,
    }
}

fn written_len(w: Written) -> Q {
    crate::num::dur_value(w.base, w.dots)
}

// ---------------------------------------------------------------------------------------
// Lyrics (S14 placement)

/// What placing the lyrics left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LyricOutcome {
    pub without_notes: u32,
    pub beyond_verses: u32,
    pub guessed: bool,
}

/// Puts the file's syllables on the notes (module comment).
pub(crate) fn place_lyrics(a: &mut Analysis) -> LyricOutcome {
    let mut out = LyricOutcome::default();
    let lyr = text::lyrics(&a.source);
    out.guessed = lyr.guessed;
    if lyr.syllables.is_empty() {
        return out;
    }
    let notes = &a.source.notes;
    let ppq = u64::from(a.source.conductor.ppq.max(1));
    // the written notes of each track by source onset: (tick, voice, key, qnote index)
    let mut by_track: BTreeMap<u16, Vec<(u64, u8, u8, usize)>> = BTreeMap::new();
    for (i, q) in a.qnotes.iter().enumerate() {
        if q.grace || q.drum.is_some() {
            continue;
        }
        let Some(n) = q.src.first().and_then(|&id| notes.get(id as usize)) else {
            continue;
        };
        by_track
            .entry(n.track)
            .or_default()
            .push((n.on, q.voice, q.key, i));
    }
    for v in by_track.values_mut() {
        // per tick: the lowest voice first, then the highest key
        v.sort_by_key(|&(t, voice, key, i)| (t, voice, std::cmp::Reverse(key), i));
    }
    let note_tracks: BTreeSet<u16> = by_track.keys().copied().collect();
    let lyric_track = text::lyric_tracks(&a.source, &lyr, &note_tracks);
    for syl in &lyr.syllables {
        let track = if note_tracks.contains(&syl.track) {
            Some(syl.track)
        } else {
            lyric_track.get(&syl.track).copied()
        };
        let target = track.and_then(|t| by_track.get(&t)).and_then(|list| {
            let i = list.partition_point(|x| x.0 < syl.tick);
            list.get(i)
                .filter(|x| x.0 == syl.tick || x.0 <= syl.tick.saturating_add(ppq))
                .map(|x| x.3)
        });
        let Some(qi) = target else {
            out.without_notes = out.without_notes.saturating_add(1);
            continue;
        };
        let q = &mut a.qnotes[qi];
        let verse = q.lyrics.len() + 1;
        if verse > MIDI_MAX_VERSES {
            out.beyond_verses = out.beyond_verses.saturating_add(1);
            continue;
        }
        q.lyrics.push((
            verse as u8,
            Lyric {
                texts: vec![syl.text.clone()],
                syllabic: syl.syllabic.as_str().to_string(),
                extend: false,
                stanza: None,
                name_order: None,
            },
        ));
    }
    out
}

// ---------------------------------------------------------------------------------------
// Parts

/// The rest phrases of a voice: from the start of the bar of a phrase's first note to the end
/// of the bar of its last note; a phrase ends after a whole bar without a note (as S10 writes
/// voice 2's spans; used for the feet of a drum staff).
fn phrases(spans: &[(Q, Q)], bars: &[Bar]) -> Vec<(Q, Q)> {
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for &(on, off) in spans {
        let first = bar_of(bars, on);
        let last = bar_of(
            bars,
            if off > on {
                off - Q::new(1, 1 << 20)
            } else {
                on
            },
        );
        used.extend(first..=last.max(first));
    }
    let mut out: Vec<(Q, Q)> = Vec::new();
    let mut prev: Option<usize> = None;
    for b in used {
        let (s, e) = (bars[b].start, bars[b].start + bars[b].len);
        match (prev, out.last_mut()) {
            (Some(p), Some(last)) if p + 1 == b => last.1 = e,
            _ => out.push((s, e)),
        }
        prev = Some(b);
    }
    out
}

/// What building the parts reports.
#[derive(Debug, Clone, Default)]
pub(crate) struct Built {
    pub parts: Vec<PartData>,
    /// Note heads written (graces included).
    pub heads: usize,
}

/// The builder's parts (module comment).
pub(crate) fn parts(run: &Run) -> Built {
    let a = &run.a;
    let timing = a.timing.as_ref().expect("emit runs after S5");
    let bars = &timing.bars;
    let n_bars = bars.len();
    let c = &a.source.conductor;
    let clock = Clock::new(c);
    let ppq = u64::from(c.ppq.max(1));
    let slash_ms = u64::from(run.params.grace_slash_ms);
    let mut built = Built::default();
    // file staff index -> (part, file staff 1-based), for per-staff keys
    let mut file_staff: Vec<(usize, usize)> = Vec::new();
    for (pi, p) in a.parts.iter().enumerate() {
        for k in 0..p.staves.len().max(1) {
            file_staff.push((pi, k + 1));
        }
    }
    let staves_of = |pi: usize| -> u8 { run.staves.get(pi).copied().unwrap_or(1).max(1) };
    // notes per part
    let mut by_part: Vec<Vec<usize>> = vec![Vec::new(); a.parts.len()];
    for (i, q) in a.qnotes.iter().enumerate() {
        if let Some(v) = by_part.get_mut(usize::from(q.part)) {
            v.push(i);
        }
    }
    let score_end = bars.last().map_or(Q::ZERO, |b| b.start + b.len);
    for (pi, sp) in a.parts.iter().enumerate() {
        let mut pd = PartData::new(sp.pid.clone());
        pd.name = sp.name.clone();
        pd.program = sp.program;
        pd.percussion = sp.percussion.is_some();
        pd.staves = i64::from(staves_of(pi));
        pd.listed = pi;
        for (bi, bar) in bars.iter().enumerate() {
            let mut md = MeasureData::new((bi + 1).to_string());
            md.length = bar.len;
            if bi == 0 || bars[bi - 1].time != bar.time {
                md.attrs.push(time_attr(bar));
            }
            pd.measures.push(md);
        }
        if pd.measures.is_empty() {
            built.parts.push(pd);
            continue;
        }
        // keys
        if !pd.percussion {
            for k in &timing.keys {
                let staves: Vec<Option<i64>> = match k.staff {
                    None => vec![None],
                    Some(fs) => match file_staff.get(usize::from(fs)) {
                        Some(&(p, s)) if p == pi => {
                            if sp.staves.len() <= 1 && staves_of(pi) > 1 {
                                (1..=i64::from(staves_of(pi))).map(Some).collect()
                            } else {
                                vec![Some(s as i64)]
                            }
                        }
                        _ => Vec::new(),
                    },
                };
                let mi = bar_of(bars, k.pos);
                let pos = (k.pos - bars[mi].start).max(Q::ZERO);
                for staff in staves {
                    pd.measures[mi].attrs.push(key_attr(k, pos, staff));
                }
            }
        }
        // clefs
        for sc in run.clefs.iter().filter(|sc| usize::from(sc.part) == pi) {
            for &(bi, _, clef) in &sc.clefs {
                if bi >= n_bars || clef == Clef::Percussion {
                    continue;
                }
                let (sign, line, octave_change) = clef.sign_line_octave();
                pd.measures[bi].attrs.push(Attr {
                    pos: Q::ZERO,
                    staff: Some(i64::from(sc.staff)),
                    value: AttrValue::Clef {
                        sign: sign.to_string(),
                        line: Some(line),
                        octave_change,
                    },
                    transpose: None,
                });
            }
        }
        // streams of the part: (staff, voice) -> qnote indices (timed, graces)
        let mut streams: BTreeMap<(u8, u8), (Vec<usize>, Vec<usize>)> = BTreeMap::new();
        for &i in &by_part[pi] {
            let q = &a.qnotes[i];
            let e = streams.entry((q.staff.max(1), q.voice.max(1))).or_default();
            if q.grace {
                e.1.push(i);
            } else {
                e.0.push(i);
            }
        }
        // per staff and bar: onsets (evidence for 5/8, 7/8) and whether a voice beyond the
        // first has notes there
        let mut evidence: BTreeMap<(u8, usize), Vec<Q>> = BTreeMap::new();
        let mut upper_busy: BTreeSet<(u8, usize)> = BTreeSet::new();
        for (&(staff, voice), (timed, _)) in &streams {
            for &i in timed {
                let q = &a.qnotes[i];
                let bi = bar_of(bars, q.on);
                evidence
                    .entry((staff, bi))
                    .or_default()
                    .push(q.on - bars[bi].start);
                if voice > 1 {
                    let last = bar_of(bars, last_point(q.on, q.off));
                    for b in bi..=last.max(bi) {
                        upper_busy.insert((staff, b));
                    }
                }
            }
        }
        for v in evidence.values_mut() {
            v.sort();
            v.dedup();
        }
        let mut first_ev: Vec<(i64, Q, usize)> = Vec::new();
        for (&(staff, voice), (timed, graces)) in &streams {
            let spans: Vec<(Q, Q)> = timed
                .iter()
                .map(|&i| (a.qnotes[i].on, a.qnotes[i].off))
                .collect();
            let rests: Vec<(Q, Q)> = if voice == 1 {
                vec![(Q::ZERO, score_end)]
            } else if pd.percussion {
                phrases(&spans, bars)
            } else {
                run.voice_spans
                    .iter()
                    .filter(|s| usize::from(s.part) == pi && s.staff == staff && s.voice == voice)
                    .map(|s| (s.from, s.to))
                    .collect()
            };
            // candidates per bar by a sweep over the onsets
            let mut order: Vec<usize> = (0..spans.len()).collect();
            order.sort_by_key(|&k| (spans[k].0, k));
            let mut next = 0usize;
            let mut open: Vec<usize> = Vec::new();
            for (bi, bar) in bars.iter().enumerate() {
                let end = bar.start + bar.len;
                while next < order.len() && spans[order[next]].0 < end {
                    open.push(order[next]);
                    next += 1;
                }
                open.retain(|&k| spans[k].1 > bar.start);
                let place = BarPlace {
                    index: bi,
                    count: n_bars,
                };
                if voice == 1 && open.is_empty() {
                    if upper_busy.contains(&(staff, bi)) {
                        let mut ev =
                            Ev::new(EvKind::Mrest, i64::from(staff), "1", bi, Q::ZERO, bar.len);
                        ev.written = Some(Written {
                            base: Base::Fraction(1),
                            dots: 0,
                        });
                        pd.events.push(ev);
                        let id = pd.events.len() - 1;
                        pd.measures[bi].events.push(id);
                        first_ev.push((i64::from(staff), bar.start, id));
                    }
                    continue;
                }
                let ev_on = evidence.get(&(staff, bi)).map_or(&[][..], Vec::as_slice);
                let mut cands = open.clone();
                cands.sort_unstable();
                let pieces = bar_pieces(bar, place, &spans, &cands, &rests, ev_on);
                for piece in pieces {
                    let id = push_piece(
                        &mut pd, &mut built, run, &piece, bar, bi, staff, voice, timed, &spans,
                    );
                    if voice == 1 {
                        first_ev.push((i64::from(staff), bar.start + piece.on, id));
                    }
                }
            }
            // grace notes: one event per (main onset, grace onset tick)
            let mut groups: BTreeMap<(Q, u64), Vec<usize>> = BTreeMap::new();
            for &g in graces {
                let q = &a.qnotes[g];
                let tick = q
                    .src
                    .first()
                    .and_then(|&id| a.source.notes.get(id as usize))
                    .map_or(0, |n| n.on);
                groups.entry((q.on, tick)).or_default().push(g);
            }
            for ((on, tick), members) in groups {
                let bi = bar_of(bars, on);
                let first = &a.qnotes[members[0]];
                let len_ticks = first
                    .src
                    .first()
                    .and_then(|&id| a.source.notes.get(id as usize))
                    .map_or(0, |n| n.off.saturating_sub(n.on));
                let ms = (clock
                    .us(tick.saturating_add(len_ticks))
                    .saturating_sub(clock.us(tick)))
                    / 1000;
                let mut ev = Ev::new(
                    EvKind::Note,
                    i64::from(staff),
                    &voice.to_string(),
                    bi,
                    on - bars[bi].start,
                    Q::ZERO,
                );
                ev.grace = Some(if ms < slash_ms {
                    GraceKind::SlashedGrace
                } else {
                    GraceKind::Grace
                });
                ev.written = Some(Written {
                    base: Base::Fraction(if len_ticks * 8 >= ppq { 8 } else { 16 }),
                    dots: 0,
                });
                let mut ms_sorted = members.clone();
                ms_sorted.sort_by_key(|&i| (a.qnotes[i].key, i));
                for i in ms_sorted {
                    ev.heads
                        .push(head(run, &a.qnotes[i], false, false, &mut built));
                }
                pd.events.push(ev);
                let id = pd.events.len() - 1;
                pd.measures[bi].events.push(id);
            }
        }
        // fermatas on voice 1 of every staff
        if !timing.fermatas.is_empty() {
            first_ev.sort_by_key(|&(s, at, id)| (s, at, id));
            let n_staves = i64::from(staves_of(pi));
            for &f in &timing.fermatas {
                for s in 1..=n_staves {
                    let lo = first_ev.partition_point(|x| x.0 < s);
                    let hi = first_ev.partition_point(|x| x.0 <= s);
                    let list = &first_ev[lo..hi];
                    let at = list.partition_point(|x| x.1 <= f);
                    let Some(&(_, start, id)) = at.checked_sub(1).map(|j| &list[j]) else {
                        continue;
                    };
                    let ev = &mut pd.events[id];
                    if start == f || (start < f && f < start + ev.dur) {
                        let post = Post::Articulation {
                            name: "fermata".to_string(),
                            dir: None,
                        };
                        if !ev.post.contains(&post) {
                            ev.post.push(post);
                        }
                    }
                }
            }
        }
        built.parts.push(pd);
    }
    // directions in the first part
    if let Some(pd) = built.parts.first_mut() {
        if !pd.measures.is_empty() {
            for t in &timing.tempo {
                let mi = bar_of(bars, t.pos);
                pd.measures[mi].plain.push((
                    (t.pos - bars[mi].start).max(Q::ZERO),
                    Plain::Tempo {
                        unit: t.mark.unit,
                        per_minute: t.mark.per_minute,
                        text: t.mark.text.clone(),
                    },
                ));
            }
            for (pos, word) in &run.tempo_words {
                let mi = bar_of(bars, *pos);
                pd.measures[mi].plain.push((
                    (*pos - bars[mi].start).max(Q::ZERO),
                    Plain::Words {
                        staff: 1,
                        text: (*word).to_string(),
                    },
                ));
            }
            for (tick, mark) in text::markers(&a.source) {
                let pos = meta_position(run, tick);
                let mi = bar_of(bars, pos);
                pd.measures[mi]
                    .plain
                    .push(((pos - bars[mi].start).max(Q::ZERO), Plain::Mark(mark)));
            }
        }
    }
    built
}

/// The last position a note covers (its end belongs to the next bar).
fn last_point(on: Q, off: Q) -> Q {
    if off > on {
        off - Q::new(1, 1 << 20)
    } else {
        on
    }
}

/// The position of a conductor event's tick (on the tick grid, a free file's axis).
fn meta_position(run: &Run, tick: u64) -> Q {
    let a = &run.a;
    let c = &a.source.conductor;
    let free = a
        .situation
        .as_ref()
        .is_some_and(|s| s.file == FileSituation::Free);
    match (free, a.timing.as_ref()) {
        (true, Some(t)) => position(&t.axis, c, tick).max(Q::ZERO),
        _ => tick_position(c, tick),
    }
}

fn key_attr(k: &KeyAt, pos: Q, staff: Option<i64>) -> Attr {
    Attr {
        pos,
        staff,
        value: AttrValue::Key {
            fifths: i64::from(k.fifths),
            mode: mode_name(k.mode).to_string(),
        },
        transpose: None,
    }
}

/// The head of a note.
fn head(run: &Run, q: &QNote, tie_start: bool, tie_stop: bool, built: &mut Built) -> Head {
    built.heads += 1;
    if run
        .percussion
        .get(usize::from(q.part))
        .copied()
        .unwrap_or(false)
    {
        // `mod.rs` gave every drum note a token (`sn` for an unmapped key); the head sounds
        // as LilyPond plays the token
        let token = q.drum.unwrap_or(UNMAPPED_DRUM);
        let key = drum_key(token).unwrap_or(i64::from(q.key));
        return Head {
            drum: Some(token),
            key,
            tie_start,
            tie_stop,
            ..Head::default()
        };
    }
    Head {
        pitch: q.spelled,
        key: i64::from(q.key),
        tie_start,
        tie_stop,
        ..Head::default()
    }
}

/// One piece as an event of the part; returns its id.
#[allow(clippy::too_many_arguments)]
fn push_piece(
    pd: &mut PartData,
    built: &mut Built,
    run: &Run,
    piece: &Piece,
    bar: &Bar,
    bi: usize,
    staff: u8,
    voice: u8,
    timed: &[usize],
    spans: &[(Q, Q)],
) -> usize {
    let a = &run.a;
    let start = bar.start + piece.on;
    let end = start + piece.dur;
    let kind = if piece.notes.is_empty() {
        EvKind::Rest
    } else {
        EvKind::Note
    };
    let mut ev = Ev::new(
        kind,
        i64::from(staff),
        &voice.to_string(),
        bi,
        piece.on,
        piece.dur,
    );
    ev.written = piece.written;
    if let Some((an, nn, unit)) = piece.tuplet {
        ev.tm = Some((an, nn));
        ev.tm_unit = Some(unit);
        ev.tup_start = piece.tup_start;
        ev.tup_stop = piece.tup_stop;
    }
    let mut members: Vec<usize> = piece.notes.clone();
    members.sort_by_key(|&k| (a.qnotes[timed[k]].key, k));
    for &k in &members {
        let q = &a.qnotes[timed[k]];
        let (on, off) = spans[k];
        let h = head(run, q, off > end, on < start, built);
        ev.heads.push(h);
        if on != start {
            continue;
        }
        // the first piece of the note: its signs and syllables
        if let Some(o) = q.ornament {
            if let Some(post) = ornament_post(o) {
                if !ev.post.contains(&post) {
                    ev.post.push(post);
                }
            }
        }
        if q.staccato && off == end && !ev.short_ok {
            ev.short_ok = true;
            ev.post.push(Post::Articulation {
                name: "staccato".to_string(),
                dir: None,
            });
        }
        for (verse, lyric) in &q.lyrics {
            ev.lyrics
                .entry(verse.to_string())
                .or_insert_with(|| lyric.clone());
        }
    }
    // a tremolo on every piece of its carrier longer than the strokes
    if let Some(w) = piece.written {
        let strokes = members
            .iter()
            .find_map(|&k| match a.qnotes[timed[k]].ornament {
                Some(Ornament::Tremolo { strokes }) => Some(strokes),
                _ => None,
            });
        if let Some(s) = strokes {
            let exp = i64::from(s) + 2;
            if written_len(w) > Q::new(1, 1i128 << exp.clamp(0, 10)) {
                ev.tremolo = Some(exp);
            }
        }
    }
    pd.events.push(ev);
    let id = pd.events.len() - 1;
    pd.measures[bi].events.push(id);
    id
}

// ---------------------------------------------------------------------------------------
// The report

/// The report from the analysis and the stage records; bars as measure indexes.
pub(crate) fn report(run: &Run, lyrics: &LyricOutcome) -> Report {
    let a = &run.a;
    let mut r = Report::new();
    let bars: &[Bar] = a.timing.as_ref().map_or(&[], |t| &t.bars);
    let pid = |i: usize| a.parts.get(i).map_or(String::new(), |p| p.pid.clone());
    if let Some(bpm) = run.estimated_bpm {
        r.add("tempo_estimated", None, Some(&format!("bpm:{bpm}")));
    }
    for q in &a.qnotes {
        if q.moved {
            r.add("quantized", bar_label(bars, q.on), None);
        }
        if q.completed {
            let how = if q.staccato { "staccato" } else { "gate" };
            r.add("durations_completed", bar_label(bars, q.on), Some(how));
        }
    }
    if let Some(m) = run.meter_estimated {
        r.add("meter_estimated", None, Some(&format!("meter:{m}")));
    }
    if let Some(p) = run.pickup_estimated {
        r.add("pickup_estimated", None, Some(&format!("pickup:{p}")));
    }
    if let Some(k) = run.key_estimated {
        let mut details = vec![format!("fifths:{}", k.fifths)];
        if k.mode == Mode::Minor {
            details.push("minor".to_string());
        }
        for d in &details {
            r.add("key_estimated", None, Some(d));
        }
    }
    if let Some(t) = &a.timing {
        for f in &t.fermatas {
            r.add("fermata_from_tempo", bar_label(bars, *f), None);
        }
    }
    for p in &run.tempo_simplified {
        r.add("tempo_simplified", bar_label(bars, *p), None);
    }
    for (token, pos) in &run.recognised {
        r.add("ornaments_recognised", bar_label(bars, *pos), Some(token));
    }
    if let Some(s) = run.swing_micro {
        // two decimals, rounded half up
        let hundredths = (u64::from(s) + 5_000) / 10_000;
        r.add(
            "swing",
            None,
            Some(&format!(
                "ratio:{}.{:02}",
                hundredths / 100,
                hundredths % 100
            )),
        );
    }
    for pos in &run.overlaps {
        r.add("overlapping_notes", bar_label(bars, *pos), None);
    }
    for pos in &run.duplicates {
        r.add("duplicate_notes", bar_label(bars, *pos), None);
    }
    for id in &a.staves_split {
        r.add("staves_split", None, Some(id));
    }
    for (i, p) in a.parts.iter().enumerate() {
        match p.origin {
            PartOrigin::FromChannels => r.add("parts_from_channels", None, Some(&pid(i))),
            PartOrigin::TracksMerged => r.add("tracks_merged", None, Some(&pid(i))),
            PartOrigin::Track => {}
        }
        if p.percussion == Some(PercSource::Guessed) {
            r.add("percussion_guessed", None, Some(&pid(i)));
        }
    }
    let zero = a
        .note_map
        .iter()
        .filter(|f| matches!(f, NoteFate::Dropped(DropReason::ZeroLength)))
        .count();
    let detail = format!("count:{zero}");
    for _ in 0..zero {
        r.add("zero_length_notes", None, Some(&detail));
    }
    if run.text_guessed || lyrics.guessed {
        r.add("text_encoding_guessed", None, None);
    }
    // midi_not_imported: the reader's and S2's counts, velocity changes, lyrics
    let mut kinds: BTreeMap<IgnoredKind, u32> = BTreeMap::new();
    for &(k, n) in &a.source.conductor.ignored {
        if n > 0 {
            *kinds.entry(k).or_default() += n;
        }
    }
    let velocity_parts = velocity_changes(a);
    if velocity_parts > 0 {
        *kinds.entry(IgnoredKind::VelocityChanges).or_default() += velocity_parts;
    }
    if lyrics.without_notes > 0 {
        *kinds.entry(IgnoredKind::LyricsWithoutNotes).or_default() += lyrics.without_notes;
    }
    if lyrics.beyond_verses > 0 {
        *kinds.entry(IgnoredKind::VersesBeyondLimit).or_default() += lyrics.beyond_verses;
    }
    for k in kinds.keys() {
        r.add("midi_not_imported", None, Some(k.token()));
    }
    for &(pos, key) in &run.unmapped {
        r.add(
            "percussion_unmapped",
            bar_label(bars, pos),
            Some(&key.to_string()),
        );
    }
    r
}

/// Parts whose notes take more than three velocities.
fn velocity_changes(a: &Analysis) -> u32 {
    let mut part_of: BTreeMap<SourceKey, usize> = BTreeMap::new();
    for (i, p) in a.parts.iter().enumerate() {
        for s in p.staves.iter().flat_map(|s| s.sources.iter()) {
            part_of.entry(*s).or_insert(i);
        }
    }
    let mut vels: BTreeMap<usize, BTreeSet<u8>> = BTreeMap::new();
    for n in &a.source.notes {
        if !matches!(
            a.note_map.get(n.id as usize),
            Some(NoteFate::Kept { .. } | NoteFate::Absorbed { .. })
        ) {
            continue;
        }
        if let Some(&p) = part_of.get(&n.source()) {
            vels.entry(p).or_default().insert(n.vel);
        }
    }
    vels.values().filter(|v| v.len() > 3).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::model::Meter;

    #[test]
    fn rest_phrases_end_after_an_empty_bar() {
        let time = Meter::new(4, 4).unwrap();
        let bars: Vec<Bar> = (0..6)
            .map(|i| Bar {
                start: Q::int(i),
                len: Q::ONE,
                time,
                pickup: false,
            })
            .collect();
        let spans = [
            (Q::new(1, 2), Q::new(3, 4)),
            (Q::new(5, 4), Q::new(3, 2)),
            (Q::new(7, 2), Q::int(4)),
        ];
        assert_eq!(
            phrases(&spans, &bars),
            vec![(Q::ZERO, Q::int(2)), (Q::int(3), Q::int(4))]
        );
    }

    #[test]
    fn ornament_signs_have_lilypond_names() {
        assert_eq!(
            ornament_post(Ornament::Trill),
            Some(Post::Articulation {
                name: "trill".into(),
                dir: None
            })
        );
        assert_eq!(
            ornament_post(Ornament::Arpeggio),
            Some(Post::Command {
                name: "arpeggio".into(),
                dir: None
            })
        );
        assert_eq!(ornament_post(Ornament::Tremolo { strokes: 3 }), None);
    }
}
