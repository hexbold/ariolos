//! The note check: every source note against LilyPond's MIDI of the imported score, per part.
//!
//! Per part, every sounding note of the source (tied notes merged, onsets and durations in
//! whole notes) must appear in LilyPond's MIDI with the same onset and key. LilyPond names its
//! tracks `<Staff name>:<Voice name>` and the importer names every staff, so tracks map back
//! to parts. Onsets and durations may differ by 2 ticks; a note may sound shorter when
//! LilyPond performs an articulation or a grace note takes its time, and a note after grace
//! notes may start up to an eighth late. Grace notes match loosely (same key, within a
//! quarter before to an eighth after their main note). Repeats are not unfolded on either
//! side.
//!
//! Ticks are i128 here, so source positions far beyond any MIDI file still compare exactly.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use crate::num::Q;
use crate::result::{ImportResult, SourceNote};

/// Tolerance of onsets and durations, in ticks.
pub const TOL: i64 = 2;
/// Pitch-class names.
pub const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
/// Most details listed.
pub const MAX_DETAILS: usize = 20;

/// A MIDI file the check cannot read (not an SMF, SMPTE division, truncated data). The message is
/// fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiError(pub &'static str);

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "midi_unreadable: {}", self.0)
    }
}

impl std::error::Error for MidiError {}

/// One note of a MIDI track: `(on, key, dur)` in ticks.
pub type MidiNote = (i64, i64, i64);

/// `(track name, notes)` per track, in file order.
pub type MidiTracks = Vec<(String, Vec<MidiNote>)>;

/// One entry of [`CheckResult`]'s details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDetail {
    pub part: String,
    pub bar: String,
    /// `missing`, `extra` or `duration`.
    pub kind: &'static str,
    pub pitch: String,
    pub expected: Option<String>,
    pub found: Option<String>,
}

/// The result of [`check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub ok: bool,
    pub notes: usize,
    pub matched: usize,
    pub mismatches: usize,
    pub details: Vec<CheckDetail>,
}

const TRUNCATED: MidiError = MidiError("the MIDI file is truncated");
/// A MIDI number or tick count beyond i64 cannot come from LilyPond, so it is refused instead
/// of wrapping.
const OVERSIZED: MidiError = MidiError("the MIDI file has an oversized number");

fn be_u32(d: &[u8], at: usize) -> Result<u32, MidiError> {
    let b = d.get(at..at + 4).ok_or(TRUNCATED)?;
    Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn be_u16(d: &[u8], at: usize) -> Result<u16, MidiError> {
    let b = d.get(at..at + 2).ok_or(TRUNCATED)?;
    Ok(u16::from_be_bytes([b[0], b[1]]))
}

/// `d[a..b]` with both ends clamped to the slice.
fn slice(d: &[u8], a: usize, b: usize) -> &[u8] {
    let a = a.min(d.len());
    &d[a..b.clamp(a, d.len())]
}

/// `(ppq, [(track name, notes)])` of a MIDI file.
pub fn read_midi_tracks(data: &[u8]) -> Result<(i64, MidiTracks), MidiError> {
    if data.get(..4) != Some(b"MThd".as_slice()) {
        return Err(MidiError("not a MIDI file"));
    }
    let hlen = be_u32(data, 4)? as usize;
    let _fmt = be_u16(data, 8)?;
    let ntrk = be_u16(data, 10)?;
    let ppq = be_u16(data, 12)?;
    if ppq & 0x8000 != 0 {
        return Err(MidiError("SMPTE time division is not supported"));
    }
    let mut pos = 8usize.saturating_add(hlen);
    let mut tracks = Vec::new();
    for _ in 0..ntrk {
        if slice(data, pos, pos.saturating_add(4)) != b"MTrk" {
            break;
        }
        let tlen = be_u32(data, pos + 4)? as usize;
        let start = pos + 8;
        tracks.push(track(slice(data, start, start.saturating_add(tlen)))?);
        pos = start.saturating_add(tlen);
    }
    Ok((i64::from(ppq), tracks))
}

/// The variable-length quantity at `i`: its value and the index after it.
fn varlen(d: &[u8], mut i: usize) -> Result<(i64, usize), MidiError> {
    let mut v: i64 = 0;
    loop {
        let b = *d.get(i).ok_or(TRUNCATED)?;
        i += 1;
        if v > i64::MAX >> 7 {
            return Err(OVERSIZED);
        }
        v = (v << 7) | i64::from(b & 0x7F);
        if b < 0x80 {
            return Ok((v, i));
        }
    }
}

/// Name and notes of one track, sorted.
fn track(d: &[u8]) -> Result<(String, Vec<MidiNote>), MidiError> {
    let (mut i, mut tick, mut status) = (0usize, 0i64, 0u8);
    let mut name = String::new();
    let mut open_notes: HashMap<(u8, u8), Vec<i64>> = HashMap::new();
    let mut notes = Vec::new();
    let at = |i: usize| d.get(i).copied().ok_or(TRUNCATED);
    while i < d.len() {
        let (delta, next) = varlen(d, i)?;
        i = next;
        tick = tick.checked_add(delta).ok_or(OVERSIZED)?;
        let b = at(i)?;
        if b >= 0x80 {
            status = b;
            i += 1;
        }
        if status == 0xFF {
            let mtype = at(i)?;
            let (ln, next) = varlen(d, i + 1)?;
            i = next;
            let ln = usize::try_from(ln).map_err(|_| OVERSIZED)?;
            if mtype == 0x03 && name.is_empty() {
                name = String::from_utf8_lossy(slice(d, i, i.saturating_add(ln))).into_owned();
            }
            i = i.saturating_add(ln);
        } else if status == 0xF0 || status == 0xF7 {
            let (ln, next) = varlen(d, i)?;
            let ln = usize::try_from(ln).map_err(|_| OVERSIZED)?;
            i = next.saturating_add(ln);
        } else {
            let (kind, ch) = (status & 0xF0, status & 0x0F);
            let nbytes = if kind == 0xC0 || kind == 0xD0 { 1 } else { 2 };
            let args = slice(d, i, i + nbytes);
            i += nbytes;
            // `args[1] > 0` decides a note-on before anything else reads `args[0]`
            let note_on = kind == 0x90 && *args.get(1).ok_or(TRUNCATED)? > 0;
            if note_on {
                open_notes.entry((ch, args[0])).or_default().push(tick);
            } else if kind == 0x80 || kind == 0x90 {
                let key = *args.first().ok_or(TRUNCATED)?;
                if let Some(q) = open_notes.get_mut(&(ch, key)).filter(|q| !q.is_empty()) {
                    let on = q.remove(0);
                    notes.push((on, i64::from(key), tick - on));
                }
            }
        }
    }
    notes.sort_unstable();
    Ok((name, notes))
}

/// `C4`, `A#3` (floor division for any key).
pub fn pitch_label(key: i64) -> String {
    format!(
        "{}{}",
        NAMES[key.rem_euclid(12) as usize],
        i128::from(key.div_euclid(12)) - 1
    )
}

fn timed_dur(n: &SourceNote) -> Q {
    n.dur.expect("a timed source note has a duration")
}

/// Source notes with tie chains merged into one sounding note.
pub fn merge_ties(notes: &[SourceNote]) -> Vec<SourceNote> {
    let mut main: Vec<SourceNote> = notes.iter().filter(|n| !n.grace).cloned().collect();
    main.sort_by_key(|n| (n.on, n.key));
    let mut by_start: HashMap<(Q, i64), Vec<usize>> = HashMap::new();
    for (i, n) in main.iter().enumerate() {
        by_start.entry((n.on, n.key)).or_default().push(i);
    }
    let mut out = Vec::new();
    let mut gone = HashSet::new();
    for n in 0..main.len() {
        if gone.contains(&n) {
            continue;
        }
        let mut cur = n;
        while main[cur].tie_start == Some(true) {
            let at = (main[cur].on + timed_dur(&main[cur]), main[cur].key);
            let nxt = by_start.get(&at).and_then(|c| {
                c.iter()
                    .copied()
                    .find(|m| !gone.contains(m) && main[*m].tie_stop == Some(true))
            });
            let Some(nxt) = nxt else {
                break;
            };
            gone.insert(nxt);
            let joined = timed_dur(&main[n]) + timed_dur(&main[nxt]);
            main[n].dur = Some(joined);
            main[n].short = main[nxt].short;
            cur = nxt;
        }
        out.push(n);
    }
    out.into_iter().map(|n| main[n].clone()).collect()
}

/// What LilyPond's MIDI sounds of unisons on one staff (one channel per
/// staff): notes of the same key starting together sound once, as the longest; when the key
/// starts again while a note still sounds, that note ends there and the new one lasts at
/// least until the old one would have ended. Returns the notes kept (cut ones marked short).
pub fn staff_unisons(mut notes: Vec<SourceNote>) -> Vec<SourceNote> {
    // insertion-ordered groups: the final sort is stable, so the group order decides ties
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut index: HashMap<(Option<i64>, i64), usize> = HashMap::new();
    for (i, n) in notes.iter().enumerate() {
        let g = *index.entry((n.staff, n.key)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(i);
    }
    let mut keep = Vec::new();
    for mut lst in groups {
        lst.sort_by(|&a, &b| {
            (notes[a].on, -timed_dur(&notes[a])).cmp(&(notes[b].on, -timed_dur(&notes[b])))
        });
        let mut prev: Option<usize> = None;
        // where the sounding note ends, when known (not after staccato)
        let mut pending: Option<Q> = None;
        for n in lst {
            let on = notes[n].on;
            if let Some(p) = prev {
                if on == notes[p].on {
                    continue;
                }
                if on < notes[p].on + timed_dur(&notes[p]) {
                    notes[p].short = true;
                }
            }
            let end = on + timed_dur(&notes[n]);
            match pending {
                Some(pe) if on < pe && pe < end => {
                    pending = (!notes[n].short).then_some(end);
                }
                Some(pe) if on < pe => notes[n].dur = Some(pe - on),
                _ => pending = (!notes[n].short).then_some(end),
            }
            keep.push(n);
            prev = Some(n);
        }
    }
    let mut kept: Vec<SourceNote> = keep.into_iter().map(|n| notes[n].clone()).collect();
    kept.sort_by_key(|n| (n.on, n.key));
    kept
}

/// `round(q * whole)`, half to even, in ticks.
fn ticks(q: Q, whole: i64) -> i128 {
    (q * Q::int(i128::from(whole))).round_half_even()
}

/// Ticks LilyPond moved everything later for leading grace notes
/// (grace notes before the first moment of the piece start at tick 0).
fn lead_grace_shift(
    source_notes: &[(String, Vec<SourceNote>)],
    ly: &[(String, Vec<MidiNote>)],
    whole: i64,
) -> i64 {
    let mains: Vec<(&str, &SourceNote)> = source_notes
        .iter()
        .flat_map(|(pid, ns)| {
            ns.iter()
                .filter(|n| !n.grace)
                .map(move |n| (pid.as_str(), n))
        })
        .collect();
    let Some(first) = mains.iter().map(|(_, n)| n.on).min() else {
        return 0;
    };
    let lead: HashSet<(&str, i64)> = source_notes
        .iter()
        .flat_map(|(pid, ns)| {
            ns.iter()
                .filter(|n| n.grace && n.on == first)
                .map(move |n| (pid.as_str(), n.key))
        })
        .collect();
    if lead.is_empty() {
        return 0;
    }
    let mut cands: Vec<i128> = Vec::new();
    for (pid, n) in &mains {
        if n.on != first {
            continue;
        }
        let mut ons: Vec<i64> = ly
            .iter()
            .find(|(p, _)| p == pid)
            .map(|(_, notes)| notes.iter().filter(|m| m.1 == n.key).map(|m| m.0).collect())
            .unwrap_or_default();
        ons.sort_unstable();
        let skip = usize::from(lead.contains(&(*pid, n.key)));
        if let Some(&on) = ons.get(skip) {
            cands.push(i128::from(on) - ticks(first, whole));
        }
    }
    match cands.into_iter().min() {
        // a shift beyond any tick cannot match a note anyway: kept within i64
        Some(c) => c.clamp(0, i128::from(i64::MAX)) as i64,
        None => 0,
    }
}

/// The detail list and its counters.
struct Details<'a> {
    part_names: &'a BTreeMap<String, String>,
    max: usize,
    list: Vec<CheckDetail>,
    mismatches: usize,
}

impl Details<'_> {
    fn add(
        &mut self,
        pid: &str,
        bar: String,
        kind: &'static str,
        key: i64,
        extra: Option<(String, String)>,
    ) {
        self.mismatches += 1;
        if self.list.len() < self.max {
            let (expected, found) = match extra {
                Some((e, f)) => (Some(e), Some(f)),
                None => (None, None),
            };
            self.list.push(CheckDetail {
                part: self
                    .part_names
                    .get(pid)
                    .cloned()
                    .unwrap_or_else(|| pid.to_string()),
                bar,
                kind,
                pitch: pitch_label(key),
                expected,
                found,
            });
        }
    }
}

/// A free MIDI note of the pool: `[on, dur, used]`.
type Cand = (i64, i64, bool);

/// CPython's `bisect.bisect_right` over the bar starts, with its probe order: the starts are not
/// sorted when a time signature has a negative length.
fn bisect_right(bar_starts: &[(String, Q)], x: Q) -> usize {
    let (mut lo, mut hi) = (0, bar_starts.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if x < bar_starts[mid].1 {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// `ticks / whole`; an error for a file with zero ticks per quarter.
fn tick_frac(t: i64, whole: i64) -> Result<Q, MidiError> {
    if whole == 0 {
        return Err(MidiError("the MIDI file has no ticks per quarter note"));
    }
    Ok(Q::new(i128::from(t), i128::from(whole)))
}

/// The check of the module comment.
pub fn check(
    source_notes: &[(String, Vec<SourceNote>)],
    midi: &[u8],
    staff_parts: &BTreeMap<String, String>,
    part_names: &BTreeMap<String, String>,
    bar_starts: &[(String, Q)],
    max_details: usize,
) -> Result<CheckResult, MidiError> {
    let (ppq, tracks) = read_midi_tracks(midi)?;
    let whole = 4 * ppq;
    // part id -> notes, in the order the parts first appear among the tracks
    let mut ly: Vec<(String, Vec<MidiNote>)> = Vec::new();
    for (name, notes) in tracks {
        let staff = name.split(':').next().unwrap_or("");
        if let Some(pid) = staff_parts.get(staff) {
            match ly.iter_mut().find(|(p, _)| p == pid) {
                Some((_, all)) => all.extend(notes),
                None => ly.push((pid.clone(), notes)),
            }
        }
    }
    let bar_of = |on: Q| -> String {
        let i = bisect_right(bar_starts, on);
        match bar_starts.get(i.saturating_sub(1)) {
            Some((label, _)) => label.clone(),
            None => String::new(),
        }
    };
    let (mut total, mut matched) = (0usize, 0usize);
    let mut details = Details {
        part_names,
        max: max_details,
        list: Vec::new(),
        mismatches: 0,
    };
    let shift = lead_grace_shift(source_notes, &ly, whole);
    if shift != 0 {
        for (_, ns) in &mut ly {
            for n in ns.iter_mut() {
                n.0 -= shift;
            }
        }
    }
    let tol = i128::from(TOL);
    for (pid, notes) in source_notes {
        let src = staff_unisons(merge_ties(notes));
        // key -> candidates, keys in first-seen order (the extras are listed in that order)
        let mut pool: Vec<(i64, Vec<Cand>)> = Vec::new();
        let mut slot: HashMap<i64, usize> = HashMap::new();
        if let Some((_, ns)) = ly.iter().find(|(p, _)| p == pid) {
            for &(on, key, dur) in ns {
                let k = *slot.entry(key).or_insert_with(|| {
                    pool.push((key, Vec::new()));
                    pool.len() - 1
                });
                pool[k].1.push((on, dur, false));
            }
        }
        for (_, lst) in &mut pool {
            lst.sort_unstable();
        }
        // notes that must keep their length pick first: a staccato note may take either
        let mut order: Vec<&SourceNote> = src.iter().collect();
        order.sort_by_key(|n| (n.on, n.key, n.short));
        for n in order {
            total += 1;
            let on = ticks(n.on, whole);
            let dur = ticks(timed_dur(n), whole);
            let mut empty = Vec::new();
            let lst = match slot.get(&n.key) {
                Some(&k) => &mut pool[k].1,
                None => &mut empty,
            };
            // LilyPond may start a note after its grace notes instead of stealing the time
            let late = if n.graced == Some(true) {
                i128::from(ppq / 2)
            } else {
                tol
            };
            let mut i = lst.partition_point(|c| i128::from(c.0) < on - tol);
            let mut hit = None;
            // the first free candidate, preferring one of the same length (unisons of two
            // staves start together on different tracks)
            while i < lst.len() && i128::from(lst[i].0) <= on + late {
                if !lst[i].2 {
                    if (i128::from(lst[i].1) - dur).abs() <= tol {
                        hit = Some(i);
                        break;
                    }
                    hit = hit.or(Some(i));
                }
                i += 1;
            }
            let Some(h) = hit else {
                details.add(pid, n.bar.clone(), "missing", n.key, None);
                continue;
            };
            lst[h].2 = true;
            let found = i128::from(lst[h].1);
            if found > dur + tol || (found < dur - tol && !n.short) {
                let extra = (
                    timed_dur(n).to_string(),
                    tick_frac(lst[h].1, whole)?.to_string(),
                );
                details.add(pid, n.bar.clone(), "duration", n.key, Some(extra));
                continue;
            }
            matched += 1;
        }
        for g in notes.iter().filter(|n| n.grace) {
            let on = ticks(g.on, whole);
            if let Some(&k) = slot.get(&g.key) {
                let lst = &mut pool[k].1;
                let ppq = i128::from(ppq);
                if let Some(c) = lst
                    .iter_mut()
                    .find(|c| !c.2 && on - ppq <= i128::from(c.0) && i128::from(c.0) < on + ppq / 2)
                {
                    c.2 = true;
                }
            }
        }
        for (key, lst) in &pool {
            for &(on, _, used) in lst {
                if !used {
                    let bar = bar_of(tick_frac(on, whole)?);
                    details.add(pid, bar, "extra", *key, None);
                }
            }
        }
    }
    Ok(CheckResult {
        ok: details.mismatches == 0,
        notes: total,
        matched,
        mismatches: details.mismatches,
        details: details.list,
    })
}

/// [`check`] on an import result: part names from `parts[].label`, [`MAX_DETAILS`].
pub fn check_import(res: &ImportResult, midi: &[u8]) -> Result<CheckResult, MidiError> {
    let names: BTreeMap<String, String> = res
        .parts
        .iter()
        .map(|p| (p.id.clone(), p.label.clone()))
        .collect();
    check(
        &res.source_notes,
        midi,
        &res.staff_parts,
        &names,
        &res.bar_starts,
        MAX_DETAILS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A track named `name` with `(on, key, dur)` notes (deltas below 128).
    fn trk(name: &str, notes: &[(u8, u8, u8)]) -> Vec<u8> {
        let mut ev: Vec<(u8, Vec<u8>)> = vec![(
            0,
            [&[0xFF, 0x03, name.len() as u8], name.as_bytes()].concat(),
        )];
        for &(on, key, dur) in notes {
            ev.push((on, vec![0x90, key, 90]));
            ev.push((on + dur, vec![0x80, key, 0]));
        }
        ev.sort_by_key(|e| e.0);
        let mut out = Vec::new();
        let mut t = 0;
        for (tick, data) in ev {
            out.push(tick - t);
            out.extend(data);
            t = tick;
        }
        out.extend([0x00, 0xFF, 0x2F, 0x00]);
        [b"MTrk".as_slice(), &(out.len() as u32).to_be_bytes(), &out].concat()
    }

    fn smf(ppq: u16, tracks: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"MThd".to_vec();
        out.extend(6u32.to_be_bytes());
        out.extend(1u16.to_be_bytes());
        out.extend((tracks.len() as u16).to_be_bytes());
        out.extend(ppq.to_be_bytes());
        for t in tracks {
            out.extend(t);
        }
        out
    }

    fn q(n: i128, d: i128) -> Q {
        Q::new(n, d)
    }

    /// A source note with only the given fields set.
    fn note(on: Q, key: i64, dur: Option<Q>, bar: &str) -> SourceNote {
        SourceNote {
            on,
            key,
            dur,
            grace: dur.is_none(),
            short: dur.is_none(),
            graced: None,
            staff: None,
            bar: bar.to_string(),
            tie_start: None,
            tie_stop: None,
        }
    }

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    fn detail(part: &str, bar: &str, kind: &'static str, pitch: &str) -> CheckDetail {
        CheckDetail {
            part: part.into(),
            bar: bar.into(),
            kind,
            pitch: pitch.into(),
            expected: None,
            found: None,
        }
    }

    #[test]
    fn midi_tracks_follow_running_status_names_and_note_offs() {
        let raw: Vec<u8> = [
            &[0x00, 0xFF, 0x03, 0x00][..],
            &[0x00, 0xFF, 0x03, 0x03, b'a', b':', b'b'],
            &[0x00, 0xFF, 0x03, 0x03, b'c', b':', b'd'],
            &[0x00, 0x90, 0x3C, 0x40],
            &[0x05, 0x3E, 0x40],
            &[0x05, 0x3C, 0x00],
            &[0x00, 0xF0, 0x02, 0x01, 0x02],
            &[0x81, 0x00, 0x80, 0x3E, 0x00],
            &[0x00, 0xFF, 0x2F, 0x00],
        ]
        .concat();
        let mut data = b"MThd".to_vec();
        data.extend([0, 0, 0, 6, 0, 0, 0, 1, 0, 96]);
        data.extend(b"MTrk");
        data.extend((raw.len() as u32).to_be_bytes());
        data.extend(&raw);
        assert_eq!(
            read_midi_tracks(&data),
            Ok((
                96,
                vec![("a:b".to_string(), vec![(0, 60, 10), (5, 62, 133)])]
            ))
        );
    }

    #[test]
    fn midi_header_length_and_track_list_end() {
        let mut data = b"MThd".to_vec();
        data.extend([0, 0, 0, 8, 0, 1, 0, 3, 0x01, 0xE0, 0, 0]);
        data.extend(trk("x", &[(0, 1, 2)]));
        data.extend(b"XXXX");
        assert_eq!(
            read_midi_tracks(&data),
            Ok((480, vec![("x".to_string(), vec![(0, 1, 2)])]))
        );
        // truncated or not MIDI
        assert_eq!(read_midi_tracks(&data[..30]), Err(TRUNCATED));
        assert_eq!(read_midi_tracks(b"MThd\x00\x00"), Err(TRUNCATED));
        assert_eq!(read_midi_tracks(b"RIFF"), Err(MidiError("not a MIDI file")));
        let smpte = [b"MThd".as_slice(), &[0, 0, 0, 6, 0, 0, 0, 0, 0xE7, 0x28]].concat();
        assert_eq!(
            read_midi_tracks(&smpte),
            Err(MidiError("SMPTE time division is not supported"))
        );
        // a delta beyond i64
        let mut huge = b"MThd".to_vec();
        huge.extend([0, 0, 0, 6, 0, 0, 0, 1, 0, 96]);
        let body = [vec![0xFF; 10], vec![0x7F, 0xFF, 0x2F, 0x00]].concat();
        huge.extend(b"MTrk");
        huge.extend((body.len() as u32).to_be_bytes());
        huge.extend(body);
        assert_eq!(read_midi_tracks(&huge), Err(OVERSIZED));
    }

    #[test]
    fn pitch_labels_floor_for_any_key() {
        let got: Vec<String> = [60, 0, -1, -13, 127, 69, 70].map(pitch_label).to_vec();
        assert_eq!(got, ["C4", "C-1", "B-2", "B-3", "G9", "A4", "A#4"]);
    }

    #[test]
    fn a_zero_length_tied_note_finds_itself_first() {
        // the note is its own tie stop, then the next one joins
        let mut zero = note(Q::ZERO, 60, Some(Q::ZERO), "1");
        zero.tie_start = Some(true);
        zero.tie_stop = Some(true);
        let mut stop = note(Q::ZERO, 60, Some(q(1, 4)), "1");
        stop.tie_stop = Some(true);
        let mut a = note(q(1, 4), 62, Some(q(1, 4)), "1");
        a.tie_start = Some(true);
        let mut b = note(q(1, 2), 62, Some(q(1, 8)), "1");
        b.tie_stop = Some(true);
        b.short = true;
        let got: Vec<(Q, i64, Option<Q>, bool)> = merge_ties(&[zero, stop, a, b])
            .iter()
            .map(|n| (n.on, n.key, n.dur, n.short))
            .collect();
        assert_eq!(
            got,
            [
                (Q::ZERO, 60, Some(q(1, 4)), false),
                (q(1, 4), 62, Some(q(3, 8)), true)
            ]
        );
    }

    #[test]
    fn mismatches_are_missing_duration_and_extra_notes() {
        let midi = smf(
            24,
            &[
                trk(
                    "a:a",
                    &[(0, 60, 24), (24, 62, 12), (60, 65, 10), (44, 67, 4)],
                ),
                trk("zz:zz", &[(0, 70, 4)]),
            ],
        );
        let notes = vec![(
            "P1".to_string(),
            vec![
                note(Q::ZERO, 60, Some(q(1, 4)), "1"),
                note(q(1, 4), 62, Some(q(1, 4)), "1"),
                note(Q::ONE, 64, Some(q(1, 2)), "2"),
                note(q(1, 2), 67, None, "1"),
            ],
        )];
        let staff_parts = map(&[("a", "P1")]);
        let bars = [("1".to_string(), Q::ZERO), ("2".to_string(), Q::ONE)];
        let chk = check(
            &notes,
            &midi,
            &staff_parts,
            &map(&[("P1", "Flute")]),
            &bars,
            20,
        )
        .unwrap();
        let mut duration = detail("Flute", "1", "duration", "D4");
        duration.expected = Some("1/4".into());
        duration.found = Some("1/8".into());
        assert_eq!(
            chk,
            CheckResult {
                ok: false,
                notes: 3,
                matched: 1,
                mismatches: 3,
                details: vec![
                    duration.clone(),
                    detail("Flute", "2", "missing", "E4"),
                    detail("Flute", "1", "extra", "F4"),
                ],
            }
        );
        // details are capped, mismatches are not; an unnamed part shows its id
        let chk = check(&notes, &midi, &staff_parts, &BTreeMap::new(), &bars, 1).unwrap();
        duration.part = "P1".into();
        assert_eq!((chk.mismatches, chk.details), (3, vec![duration]));
    }

    #[test]
    fn leading_grace_notes_shift_the_midi() {
        let midi = smf(24, &[trk("a:a", &[(0, 59, 6), (6, 60, 24)])]);
        let notes = vec![(
            "P1".to_string(),
            vec![
                note(Q::ZERO, 59, None, "1"),
                note(Q::ZERO, 60, Some(q(1, 4)), "1"),
            ],
        )];
        let ly = vec![("P1".to_string(), vec![(0, 59, 6), (6, 60, 24)])];
        assert_eq!(lead_grace_shift(&notes, &ly, 96), 6);
        let bars = [("1".to_string(), Q::ZERO)];
        let chk = check(
            &notes,
            &midi,
            &map(&[("a", "P1")]),
            &BTreeMap::new(),
            &bars,
            20,
        )
        .unwrap();
        assert!(chk.ok && chk.notes == 1 && chk.matched == 1, "{chk:?}");
    }

    #[test]
    fn graced_notes_may_start_late_and_short_ones_end_early() {
        let midi = smf(24, &[trk("a:a", &[(10, 60, 5)])]);
        let mut n = note(Q::ZERO, 60, Some(q(1, 4)), "1");
        n.graced = Some(true);
        n.short = true;
        let mut notes = vec![("P1".to_string(), vec![n])];
        let staff_parts = map(&[("a", "P1")]);
        let names = map(&[("P1", "Flute")]);
        let bars = [("1".to_string(), Q::ZERO)];
        assert!(
            check(&notes, &midi, &staff_parts, &names, &bars, 20)
                .unwrap()
                .ok
        );
        notes[0].1[0].graced = Some(false);
        let chk = check(&notes, &midi, &staff_parts, &names, &bars, 20).unwrap();
        assert_eq!(
            (chk.ok, chk.matched, chk.mismatches, chk.details),
            (
                false,
                0,
                2,
                vec![
                    detail("Flute", "1", "missing", "C4"),
                    detail("Flute", "1", "extra", "C4")
                ]
            )
        );
    }

    #[test]
    fn zero_ticks_per_quarter_fails() {
        let midi = smf(0, &[trk("a:a", &[(0, 60, 0)])]);
        let notes = vec![("P1".to_string(), Vec::new())];
        let bars = [("1".to_string(), Q::ZERO)];
        assert!(check(
            &notes,
            &midi,
            &map(&[("a", "P1")]),
            &BTreeMap::new(),
            &bars,
            20
        )
        .is_err());
    }
}
