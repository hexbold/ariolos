//! From the interpreted timeline to MusicXML: voices dissolved or numbered, ties resolved,
//! events cut into measures, beams and accidentals decided, then every part written out
//! measure by measure together with its source-map events.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{json, Map, Value};

use crate::error::{ExportError, R};
use crate::interp::written_for;
use crate::measures::{self, Measure};
use crate::notation;
use crate::playback::{self, Route, DRUM_CHANNEL};
use crate::posts::dynamic_element;
use crate::q::{lcm, Q};
use crate::srcmap::Spans;
use crate::timeline::*;
use crate::xml::El;

const MAX_DIVISIONS: i128 = 1 << 30;

/// A piece by voice and index.
type PieceId = (VoiceId, usize);

#[derive(Debug, Clone)]
struct Piece {
    ev: usize,
    measure: usize,
    onset: Q,
    dur: Q,
    written: Option<Written>,
    first: bool,
    last: bool,
    /// Split notes are tied across the cut.
    tie_in: bool,
    tie_out: bool,
    measure_rest: bool,
}

struct Insert {
    at: Q,
    seq: usize,
    what: InsertKind,
}

enum InsertKind {
    /// A timed direction with its staff and the voice it belongs to.
    Dir(DirEv, StaffId, Option<VoiceId>),
    Attr(El),
    /// Written as it is (an instrument change's `<sound>`).
    Raw(El),
    Harmony(HarmonyEv),
    Figure(FigureEv),
}

pub struct Built {
    pub root: El,
    pub srcmap: Value,
}

// ---- preparation ------------------------------------------------------------------------------

fn is_sounding(e: &Event) -> bool {
    matches!(e.kind, EvKind::Note(_) | EvKind::Rest { .. })
}

/// A NullVoice only aligns lyrics (the interpretation moves them to printed notes): its
/// notes and rests become skips, so it is neither written nor played.
fn silence_null_voices(tl: &mut Timeline) {
    for v in tl.voices.iter_mut().filter(|v| v.null) {
        for e in &mut v.events {
            e.kind = EvKind::Skip;
            e.marks.clear();
        }
    }
}

/// Voices without notes or rests (a `\global` line, a Dynamics context, spacer lines) hand
/// their directions to the voice they run beside and disappear.
fn dissolve(tl: &mut Timeline) {
    let n = tl.voices.len();
    let sounding: Vec<bool> = tl
        .voices
        .iter()
        .map(|v| v.events.iter().any(is_sounding))
        .collect();
    for v in 0..n {
        if sounding[v] || tl.voices[v].events.is_empty() {
            continue;
        }
        let home = tl.voices[v].home;
        let part = tl.voices[v].part;
        let target = tl.voices[v]
            .merge_into
            .filter(|t| sounding[*t])
            .or_else(|| {
                tl.staves[home]
                    .implicit_voice
                    .filter(|t| *t != v && sounding[*t])
            })
            .or_else(|| (0..n).find(|t| *t != v && sounding[*t] && tl.voices[*t].home == home))
            .or_else(|| (0..n).find(|t| *t != v && sounding[*t] && tl.voices[*t].part == part));
        let events = std::mem::take(&mut tl.voices[v].events);
        let mut seq = 1_000_000_000usize + v * 100_000;
        for e in events {
            if let (Some(t), Some(src)) = (target, e.src) {
                tl.moved_attach.push((t, e.onset, src));
            }
            for (d, at) in e
                .dirs
                .into_iter()
                .map(|d| (d, e.onset))
                .chain(e.dirs_after.into_iter().map(|d| (d, e.onset)))
            {
                seq += 1;
                tl.parts[part].dirs.push(TimedDir {
                    dir: d,
                    anchor: Anchor::Time {
                        staff: e.staff,
                        voice: target,
                        at,
                    },
                    seq,
                });
            }
        }
    }
}

/// Moments where a voice's music changes Voice context, `true` where Voice "1" (the first
/// branch of `<< .. \\ .. >>`) ends. A first branch that starts where the previous one ended
/// goes on in the same context.
fn context_changes(voice: &Voice) -> Vec<(Q, bool)> {
    let mut changes: Vec<(Q, bool)> = Vec::new();
    for &(t, e) in &voice.branches {
        if !voice.branches.iter().any(|b| b.1 == t) {
            changes.push((t, false));
        }
        if !voice.branches.iter().any(|b| b.0 == e) {
            changes.push((e, true));
        }
    }
    changes.sort();
    changes.dedup_by_key(|c| c.0);
    changes
}

/// Pairs each `~` with the same pitch in the next note of the voice; a tie without a
/// partner is dropped, as LilyPond drops it. A tie does not reach into another Voice
/// context.
fn resolve_ties(tl: &mut Timeline) -> R<()> {
    for voice in &mut tl.voices {
        let changes = context_changes(voice);
        let evs = &mut voice.events;
        let mut prev: Option<usize> = None;
        for i in 0..evs.len() {
            if evs[i].grace.is_some() {
                continue;
            }
            if let Some(p) = prev {
                let adjacent = evs[p].onset.add(evs[p].dur)? == evs[i].onset
                    && !changes.iter().any(|c| c.0 == evs[i].onset);
                let (left, right) = evs.split_at_mut(i);
                let a = &mut left[p];
                let b = &mut right[0];
                if adjacent {
                    if let (EvKind::Note(ha), EvKind::Note(hb)) = (&mut a.kind, &mut b.kind) {
                        let all = a.tie_post;
                        for h in ha.iter_mut() {
                            if !(all || h.tie_post) {
                                continue;
                            }
                            let same = hb.iter().position(|x| !x.tie_stop && x.pitch == h.pitch);
                            let pick = same.or_else(|| {
                                hb.iter().position(|x| {
                                    !x.tie_stop && x.pitch.height() == h.pitch.height()
                                })
                            });
                            if let Some(j) = pick {
                                h.tie_start = true;
                                hb[j].tie_stop = true;
                                hb[j].tie_respelled = same.is_none();
                            }
                        }
                    }
                }
            }
            prev = Some(i);
        }
    }
    Ok(())
}

fn cut(len: Q) -> R<Vec<(Q, Option<Written>)>> {
    if let Some(w) = written_for(len) {
        return Ok(vec![(len, Some(w))]);
    }
    // Greedy split into note values without dots.
    let mut out = Vec::new();
    let mut rest = len;
    let mut unit = Q::int(8);
    let mut guard = 0;
    while !rest.is_zero() && guard < 64 {
        guard += 1;
        if unit <= rest {
            out.push((unit, written_for(unit)));
            rest = rest.sub(unit)?;
        } else {
            unit = unit.div(Q::int(2))?;
            if unit < Q::new(1, 1024)? {
                out.push((rest, None));
                break;
            }
        }
    }
    Ok(out)
}

fn pieces_of(voice: &Voice, ms: &[Measure]) -> R<Vec<Piece>> {
    let mut out = Vec::with_capacity(voice.events.len());
    for (i, e) in voice.events.iter().enumerate() {
        if let Some(g) = &e.grace {
            let m = if g.after {
                measures::find_ending(ms, e.onset)
            } else {
                measures::find(ms, e.onset)
            };
            out.push(Piece {
                ev: i,
                measure: m,
                onset: e.onset,
                dur: Q::ZERO,
                written: e.written,
                first: true,
                last: true,
                tie_in: false,
                tie_out: false,
                measure_rest: false,
            });
            continue;
        }
        let is_mrest = matches!(e.kind, EvKind::Rest { measure: true, .. });
        let end = e.onset.add(e.dur)?;
        let mut m = measures::find(ms, e.onset);
        let mut t = e.onset;
        let mut first = true;
        if end <= ms[m].end || m + 1 == ms.len() || !e.tuplets.is_empty() {
            let full = is_mrest && e.onset == ms[m].start && end == ms[m].end;
            out.push(Piece {
                ev: i,
                measure: m,
                onset: e.onset,
                dur: e.dur,
                written: if is_mrest && !full {
                    written_for(e.dur)
                } else {
                    e.written
                },
                first: true,
                last: true,
                tie_in: false,
                tie_out: false,
                measure_rest: is_mrest && full,
            });
            continue;
        }
        let tie = matches!(e.kind, EvKind::Note(_));
        let mut chunks: Vec<(usize, Q, Q, Option<Written>, bool)> = Vec::new();
        while t < end {
            let stop = ms[m].end.min(end);
            let len = stop.sub(t)?;
            let full = t == ms[m].start && stop == ms[m].end;
            if is_mrest && full {
                chunks.push((m, t, len, None, true));
            } else {
                let mut tt = t;
                for (l, w) in cut(len)? {
                    chunks.push((m, tt, l, w, false));
                    tt = tt.add(l)?;
                }
            }
            t = stop;
            if m + 1 < ms.len() {
                m += 1;
            } else if t < end {
                // Past the last measure: the rest of the note stays in it.
                let len = end.sub(t)?;
                chunks.push((m, t, len, written_for(len), false));
                break;
            }
        }
        let n = chunks.len();
        for (k, (m, t, len, w, full)) in chunks.into_iter().enumerate() {
            out.push(Piece {
                ev: i,
                measure: m,
                onset: t,
                dur: len,
                written: w,
                first,
                last: k + 1 == n,
                tie_in: tie && !first,
                tie_out: tie && k + 1 < n,
                measure_rest: full,
            });
            first = false;
        }
    }
    Ok(out)
}

fn number_voices(tl: &mut Timeline, pieces: &[Vec<Piece>]) {
    let mut taken: HashMap<(PartId, u32), HashSet<usize>> = HashMap::new();
    let mut order: Vec<VoiceId> = (0..tl.voices.len()).collect();
    order.sort_by_key(|v| (tl.voices[*v].priority, *v));
    for v in order {
        if pieces[v].is_empty() {
            continue;
        }
        let voice = &tl.voices[v];
        let used: HashSet<usize> = pieces[v].iter().map(|p| p.measure).collect();
        let staff_no = tl.staves[voice.home].number;
        let base = 4 * (staff_no - 1) + 1;
        let mut n = base + voice.hint;
        loop {
            let entry = taken.entry((voice.part, n)).or_default();
            if entry.is_disjoint(&used) {
                entry.extend(used.iter().copied());
                break;
            }
            n += 1;
        }
        tl.voices[v].number = n;
    }
}

fn quarters(len: Q) -> R<Q> {
    len.mul(Q::int(4))
}

// ---- writing ---------------------------------------------------------------------------------

struct Ctx<'t> {
    tl: &'t Timeline,
    ms: &'t [Measure],
    pieces: &'t [Vec<Piece>],
    divisions: i128,
    spans: Option<&'t Spans>,
    /// (voice, piece) -> beams
    beams: HashMap<(VoiceId, usize), Vec<(u32, &'static str)>>,
    /// The first note of each beam -> its last note.
    beam_ends: HashMap<PieceId, PieceId>,
    /// tuplet id -> (first (voice, piece), last (voice, piece), level)
    tuplet_ends: HashMap<usize, (PieceId, PieceId)>,
    accidentals: HashMap<(VoiceId, usize), Vec<Option<&'static str>>>,
    /// (voice, piece) -> number of its roll, where it needs one.
    arpeggios: HashMap<(VoiceId, usize), u32>,
    events: Vec<Value>,
    objects: Vec<Value>,
    /// Post-event offsets of dissolved spacer lines, by the voice they moved to.
    moved: HashMap<VoiceId, Vec<(Q, usize)>>,
    /// The tempo the MIDI starts with (quarters per minute), written at the start when no
    /// metronome mark stands there.
    start_tempo: Option<f64>,
    /// Numbers of the open spans of the part being written.
    numbers: Numbers,
    /// What each pedal mark writes (`engrave_pedals`).
    pedals: HashMap<PedalAt, Vec<PedalOut>>,
    /// The octave-shift brackets LilyPond engraves, by the `seq` of the `\ottava` that ends or
    /// starts them (`engrave_ottavas`).
    ottavas: HashMap<usize, OttavaPlan>,
}

/// What one `\ottava` engraves: the end of the open bracket (id, size), the start of a new
/// one (id, type, size), or nothing (`\ottava #0` with none open, another `\ottava` at the
/// moment of the staff's first).
#[derive(Debug, Clone, Copy, Default)]
struct OttavaPlan {
    stop: Option<(usize, u32)>,
    start: Option<(usize, &'static str, u32)>,
}

/// Whose direction this is: the voice it belongs to, or the staff of a timed direction
/// without one; `seq` for a timed direction, (event, index) for one of an event's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DirFrom {
    owner: DirOwner,
    seq: Option<usize>,
    at: Option<(usize, usize)>,
}

/// Where a pedal mark stands: (voice, event, index in its directions), or the `seq` of a
/// timed direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PedalAt {
    Event(VoiceId, usize, usize),
    Timed(usize),
}

/// A pedal sign or line end as written: without `sign` no text prints, without `line` no
/// bracket line (a bracket LilyPond drops).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PedalOut {
    action: PedalAction,
    sign: bool,
    line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirOwner {
    Voice(VoiceId),
    Staff(StaffId),
}

/// MusicXML's largest number-level.
const MAX_NUMBER: u32 = 16;

/// A start/stop span as the writer knows it: a slur by its voice and its number there, a
/// tuplet bracket by id, a trill line or glissando by voice, an octave-shift bracket by id
/// (`engrave_ottavas`), the dashes of a text crescendo (`false`) or a text span (`true`) by
/// their owner (LilyPond engraves one of each per voice).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Span {
    Slur(VoiceId, u32),
    Tuplet(usize),
    Trill(VoiceId),
    Glissando(VoiceId),
    OctaveShift(usize),
    Dashes(DirOwner, bool),
}

impl Span {
    /// Spans of one kind share the numbers.
    fn kind(self) -> u8 {
        match self {
            Span::Slur(..) => 0,
            Span::Tuplet(_) => 1,
            Span::Trill(_) => 2,
            Span::Glissando(_) => 3,
            Span::OctaveShift(_) => 4,
            Span::Dashes(..) => 5,
        }
    }
}

/// MusicXML numbers the start/stop pairs of a part across its voices and staves: spans that
/// overlap in document order need different numbers (a voice can leave a slur open across
/// the bar line while the voice written after it starts its own). Numbers are given while
/// the part is written, in document order: a start takes the lowest number no open span of
/// its kind holds, its stop gives the number back.
#[derive(Default)]
struct Numbers {
    open: Vec<(Span, u32)>,
}

impl Numbers {
    fn start(&mut self, span: Span) -> u32 {
        let n = (1..=MAX_NUMBER)
            .find(|n| {
                !self
                    .open
                    .iter()
                    .any(|(s, m)| s.kind() == span.kind() && m == n)
            })
            .unwrap_or(1);
        self.open.push((span, n));
        n
    }

    /// The number of the open span this stop ends, `None` when none is open.
    fn stop(&mut self, span: Span) -> Option<u32> {
        let i = self.open.iter().rposition(|(s, _)| *s == span)?;
        Some(self.open.remove(i).1)
    }

    /// The number of either end of a span known by a unique id, whichever comes first in the
    /// document: the first takes a number, the second gives it back (an octave shift of one
    /// voice can stop before another voice of the staff, written later, starts it).
    fn pair(&mut self, span: Span) -> u32 {
        self.stop(span).unwrap_or_else(|| self.start(span))
    }
}

impl Ctx<'_> {
    /// A source-map object for a directive written at measure `mi` of part `p`.
    fn object(&mut self, p: PartId, mi: usize, kind: &str, src: Option<usize>, extra: Value) {
        let (Some(off), Some(spans)) = (src, self.spans) else {
            return;
        };
        let Some((s, e)) = spans.directive_span(off) else {
            return;
        };
        let mut o = Map::new();
        o.insert("part".into(), json!(p));
        o.insert("measure".into(), json!(self.ms[mi].number));
        o.insert("kind".into(), json!(kind));
        o.insert("span".into(), json!([s, e]));
        if let Value::Object(x) = extra {
            o.extend(x);
        }
        self.objects.push(Value::Object(o));
    }
}

impl Ctx<'_> {
    fn dur_text(&self, len: Q) -> R<String> {
        let v = quarters(len)?.mul(Q::new(self.divisions, 1)?)?;
        if v.den() != 1 {
            return Err(ExportError::limit("durations need too fine a division"));
        }
        Ok(v.num().to_string())
    }
}

/// Letters `\mark \default` in time order per part and drops marks repeated by staves that
/// share a `\global` line.
/// Where a direction sits: (voice, event, in `dirs_after`, index) or (part, index of a
/// timed direction).
#[derive(Clone, Copy)]
enum DirLoc {
    Event(VoiceId, usize, bool, usize),
    Timed(PartId, usize),
}

/// Numbers the hairpins of a part that sound at the same time (two voices or staves), so
/// each stop pairs with its start; a hairpin alone keeps number 1.
fn number_wedges(tl: &mut Timeline) -> R<()> {
    // Hairpins of each voice (or of a staff's timed directions without a voice), in order:
    // (moment, order, loc, is a start).
    type Group = Vec<(Q, (u8, usize, usize), DirLoc, bool)>;
    let mut groups: BTreeMap<(PartId, Option<VoiceId>, StaffId), Group> = BTreeMap::new();
    let wedge = |k: &DirKind| match k {
        DirKind::Wedge { ty, .. } => Some(*ty != "stop"),
        _ => None,
    };
    for (v, voice) in tl.voices.iter().enumerate() {
        for (e, ev) in voice.events.iter().enumerate() {
            let end = ev.onset.add(ev.dur)?;
            for (after, list, at) in [(false, &ev.dirs, ev.onset), (true, &ev.dirs_after, end)] {
                for (i, d) in list.iter().enumerate() {
                    if let Some(start) = wedge(&d.kind) {
                        let order = (u8::from(after) * 2, e, i);
                        groups.entry((voice.part, Some(v), 0)).or_default().push((
                            at,
                            order,
                            DirLoc::Event(v, e, after, i),
                            start,
                        ));
                    }
                }
            }
        }
    }
    for (p, part) in tl.parts.iter().enumerate() {
        for (i, d) in part.dirs.iter().enumerate() {
            if let Some(start) = wedge(&d.dir.kind) {
                let Anchor::Time { staff, voice, at } = &d.anchor;
                let key = (p, *voice, if voice.is_some() { 0 } else { *staff });
                let order = (1, d.seq, 0);
                groups
                    .entry(key)
                    .or_default()
                    .push((*at, order, DirLoc::Timed(p, i), start));
            }
        }
    }
    // Hairpins per part: (start, end, locations).
    let mut spans: BTreeMap<PartId, Vec<(Q, Q, Vec<DirLoc>)>> = BTreeMap::new();
    for ((p, _, _), mut list) in groups {
        list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut open: Option<(Q, DirLoc)> = None;
        for (at, _, loc, start) in list {
            match (start, open.take()) {
                (true, prev) => {
                    if let Some((s, l)) = prev {
                        spans.entry(p).or_default().push((s, at, vec![l]));
                    }
                    open = Some((at, loc));
                }
                (false, Some((s, l))) => spans.entry(p).or_default().push((s, at, vec![l, loc])),
                (false, None) => {}
            }
        }
        if let Some((s, l)) = open {
            spans.entry(p).or_default().push((s, tl.end, vec![l]));
        }
    }
    for (_, mut list) in spans {
        list.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut active: Vec<(Q, u32)> = Vec::new();
        for (start, end, locs) in list {
            active.retain(|(e, _)| *e > start);
            // MusicXML numbers levels 1 to 6.
            let n = (1..=6)
                .find(|n| active.iter().all(|(_, m)| m != n))
                .unwrap_or(1);
            active.push((end, n));
            for loc in locs {
                let d = match loc {
                    DirLoc::Event(v, e, false, i) => &mut tl.voices[v].events[e].dirs[i],
                    DirLoc::Event(v, e, true, i) => &mut tl.voices[v].events[e].dirs_after[i],
                    DirLoc::Timed(p, i) => &mut tl.parts[p].dirs[i].dir,
                };
                if let DirKind::Wedge { number, .. } = &mut d.kind {
                    *number = n;
                }
            }
        }
    }
    Ok(())
}

fn resolve_marks(tl: &mut Timeline) {
    for part in &mut tl.parts {
        let mut idx: Vec<usize> = (0..part.dirs.len()).collect();
        idx.sort_by(|a, b| {
            let (Anchor::Time { at: ta, .. }, Anchor::Time { at: tb, .. }) =
                (&part.dirs[*a].anchor, &part.dirs[*b].anchor);
            ta.cmp(tb).then(part.dirs[*a].seq.cmp(&part.dirs[*b].seq))
        });
        let mut counter = 0u32;
        let mut seen: Vec<(Q, DirKind)> = Vec::new();
        let mut drop: Vec<usize> = Vec::new();
        for i in idx {
            let Anchor::Time { at, .. } = part.dirs[i].anchor.clone();
            let kind = part.dirs[i].dir.kind.clone();
            let score_level = matches!(
                kind,
                DirKind::MarkAuto(_)
                    | DirKind::Rehearsal { .. }
                    | DirKind::Segno
                    | DirKind::Coda
                    | DirKind::Signs { .. }
                    | DirKind::Form { .. }
            );
            if score_level {
                if seen.iter().any(|(t, k)| *t == at && *k == kind) {
                    drop.push(i);
                    continue;
                }
                seen.push((at, kind.clone()));
            }
            if let DirKind::MarkAuto(n) = kind {
                counter = match n {
                    Some(n) => n,
                    None => counter + 1,
                };
                part.dirs[i].dir.kind = DirKind::Rehearsal {
                    text: crate::interp::mark_letter(counter),
                    bold: false,
                };
            }
        }
        drop.sort_unstable();
        for i in drop.into_iter().rev() {
            part.dirs.remove(i);
        }
    }
}

/// The slurs as LilyPond engraves them, for the MusicXML only (the playback reads every `(`
/// and `)`): the marks it ignores are dropped or renumbered (`Event::slur_fixes`), and in
/// each voice a slur that never ends ("unterminated slur": LilyPond removes it) or a stop
/// without a start is left out (`slur_plan`).
pub(crate) fn engrave_slurs(tl: &mut Timeline) {
    for voice in &mut tl.voices {
        let plan = slur_plan(voice);
        for (ev, marks) in voice.events.iter_mut().zip(plan) {
            ev.slur_fixes.clear();
            ev.marks = marks.into_iter().filter_map(Result::ok).collect();
        }
    }
}

/// Why LilyPond does not engrave a slur mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlurDrop {
    /// A `(` while a slur of its kind is open ("already have slur").
    Already,
    /// A `)` with none open ("cannot end slur").
    CannotEnd,
    /// A `(` its voice never ends ("unterminated slur").
    Unterminated,
}

/// What becomes of each mark of each event of `voice` when LilyPond engraves the slurs, by
/// event and mark: the mark (a slur renumbered as its `slur_fixes` say), or why it is left
/// out. Marks other than slurs stay as they are.
pub(crate) fn slur_plan(voice: &Voice) -> Vec<Vec<Result<Mark, SlurDrop>>> {
    let mut plan: Vec<Vec<Result<Mark, SlurDrop>>> = voice
        .events
        .iter()
        .map(|ev| ev.marks.iter().cloned().map(Ok).collect())
        .collect();
    for (marks, ev) in plan.iter_mut().zip(&voice.events) {
        for &(side, n, to) in &ev.slur_fixes {
            let Some(i) = marks.iter().position(|m| *m == Ok(Mark::Slur(side, n))) else {
                continue;
            };
            marks[i] = match (to, side) {
                (Some(m), _) => Ok(Mark::Slur(side, m)),
                (None, Side::Start) => Err(SlurDrop::Already),
                (None, Side::Stop) => Err(SlurDrop::CannotEnd),
            };
        }
    }
    // (number, event, mark) of the open starts; stops without a start.
    let mut open: Vec<(u32, usize, usize)> = Vec::new();
    let mut unpaired: Vec<(usize, usize)> = Vec::new();
    for (e, marks) in plan.iter().enumerate() {
        for (i, m) in marks.iter().enumerate() {
            match m {
                Ok(Mark::Slur(Side::Start, n)) => open.push((*n, e, i)),
                Ok(Mark::Slur(Side::Stop, n)) => match open.iter().rposition(|o| o.0 == *n) {
                    Some(k) => {
                        open.remove(k);
                    }
                    None => unpaired.push((e, i)),
                },
                _ => {}
            }
        }
    }
    for (e, i) in unpaired {
        plan[e][i] = Err(SlurDrop::CannotEnd);
    }
    for (_, e, i) in open {
        plan[e][i] = Err(SlurDrop::Unterminated);
    }
    plan
}

/// Trill lines as LilyPond engraves them, for the MusicXML only (the playback reads the marks
/// as written). A `\stopTrillSpan` on a spacer ends the line at the last note before it in the
/// voice itself. A voice of spacers beside another in one LilyPond Voice
/// (`<< { c''1\startTrillSpan } { s2. s4\stopTrillSpan } >>`) is dissolved with its marks, so
/// its starts and stops go to the voice it joins: to the note there at their moment, else the
/// last note before. At each moment a stop ends the open line before a start begins one; a
/// stop with none open and a start while one is open are left out. A line still open at the
/// end is closed on the voice's last note. This balanced MusicXML approximation cannot
/// distinguish its onset from the end of the music: `wavy-line` has no time offset and
/// lives inside a note. The Ariolos engraver retains the open end and draws to the barline.
fn engrave_trills(tl: &mut Timeline) {
    let stop = Mark::TrillSpan(Side::Stop);
    let start = Mark::TrillSpan(Side::Start);
    let sounding: Vec<bool> = tl
        .voices
        .iter()
        .map(|v| v.events.iter().any(is_sounding))
        .collect();
    // The last note before `before` that starts at `at` or earlier (`strict`: earlier).
    let last_note = |evs: &[Event], at: Q, before: usize, strict: bool| {
        (0..before).rev().find(|j| {
            let ev = &evs[*j];
            matches!(ev.kind, EvKind::Note(_))
                && ev.grace.is_none()
                && (ev.onset < at || !strict && ev.onset == at)
        })
    };
    // Marks moved off spacers, by (voice, event): (moment, is a start).
    let mut moved: HashMap<(VoiceId, usize), Vec<(Q, bool, Option<ariolos_score::model::Dir>)>> =
        HashMap::new();
    for v in 0..tl.voices.len() {
        let merged = tl.voices[v]
            .merge_into
            .filter(|m| !sounding[v] && sounding[*m]);
        for i in 0..tl.voices[v].events.len() {
            let ev = &tl.voices[v].events[i];
            if !matches!(ev.kind, EvKind::Skip) {
                continue;
            }
            let at = ev.onset;
            let direction = ev.trill_dir;
            for side in [Side::Stop, Side::Start] {
                let mark = Mark::TrillSpan(side);
                if !tl.voices[v].events[i].marks.contains(&mark) {
                    continue;
                }
                let target = match merged {
                    Some(m) => {
                        let evs = &tl.voices[m].events;
                        last_note(evs, at, evs.len(), false).map(|j| (m, j))
                    }
                    None if side == Side::Stop => {
                        last_note(&tl.voices[v].events, at, i, true).map(|j| (v, j))
                    }
                    None => None,
                };
                if let Some(key) = target {
                    tl.voices[v].events[i].marks.retain(|m| *m != mark);
                    moved
                        .entry(key)
                        .or_default()
                        .push((at, side == Side::Start, direction));
                }
            }
        }
    }
    for (v, voice) in tl.voices.iter_mut().enumerate() {
        let mut open = false;
        let mut last = None;
        for (e, ev) in voice.events.iter_mut().enumerate() {
            if matches!(ev.kind, EvKind::Note(_)) {
                last = Some(e);
            }
            let mut marks = moved.remove(&(v, e)).unwrap_or_default();
            if ev.marks.contains(&stop) {
                marks.push((ev.onset, false, None));
            }
            if ev.marks.contains(&start) {
                marks.push((ev.onset, true, ev.trill_dir));
            }
            if marks.is_empty() {
                continue;
            }
            let at = ev
                .marks
                .iter()
                .position(|m| *m == stop || *m == start)
                .unwrap_or(ev.marks.len());
            ev.marks.retain(|m| *m != stop && *m != start);
            // In time order, a stop before a start at one moment.
            marks.sort_by_key(|&(at, starts, _)| (at, starts));
            let mut keep = Vec::new();
            for (_, starts, direction) in marks {
                if starts != open {
                    if starts {
                        ev.trill_dir = direction;
                    }
                    keep.push(if starts { start.clone() } else { stop.clone() });
                    open = starts;
                }
            }
            let at = at.min(ev.marks.len());
            ev.marks.splice(at..at, keep);
        }
        if open {
            if let Some(e) = last {
                voice.events[e].marks.push(stop.clone());
            }
        }
    }
}

/// The pedal marks as LilyPond's Piano_pedal_engraver engraves them, per staff and pedal in
/// time order (from any voice of the staff), by where each mark stands; the `<pedal>` marks of a
/// part with several staves pair as one staff's, as MusicXML numbers them per part. At a moment
/// the marks there are one release and one press at most. Text style: a release with the pedal
/// up prints nothing ("cannot find start of piano pedal"), and a press with it then prints no
/// sign; a press while down prints "Ped." again, the open pedal ending without a sign. Bracket
/// and mixed styles: a release with no bracket open prints nothing; a press while one is open
/// drops that bracket (its start is written without a line) and starts a new one, mixed with
/// "Ped." again; a release and a press at once are a notch, without text. The una corda pedal's
/// text style prints nothing for a change. Only marks that are written count: a voice not
/// written in a measure (`written_pieces`) takes its marks with it.
fn engrave_pedals(tl: &Timeline, pieces: &[Vec<Piece>]) -> HashMap<PedalAt, Vec<PedalOut>> {
    // The lane a mark is paired in: the staff's for the una corda pedal (its brackets are
    // numbered per staff), the part's for a `<pedal>` (one number per pedal in a part, so marks
    // of two staves pair as one staff's).
    let lane = |staff: StaffId, p: Pedal| match p {
        Pedal::Sustain => (tl.staves[staff].part, usize::MAX, 0u8),
        Pedal::Sostenuto => (tl.staves[staff].part, usize::MAX, 1),
        Pedal::UnaCorda => (tl.staves[staff].part, staff, 2),
    };
    // Only the marks written count: an event's directions go with its first piece, unless the
    // voice is not written in that measure (`written_pieces`).
    let mut written: HashSet<(VoiceId, usize)> = HashSet::new();
    for p in 0..tl.parts.len() {
        written.extend(written_pieces(tl, pieces, p).1.into_keys());
    }
    let mut first: HashSet<(VoiceId, usize)> = HashSet::new();
    for (v, ps) in pieces.iter().enumerate() {
        for pc in ps {
            if pc.first && written.contains(&(v, pc.measure)) {
                first.insert((v, pc.ev));
            }
        }
    }
    // Per lane: (moment, where, mark), events first, in time order.
    type Marks = Vec<((Q, bool, usize), PedalAt, PedalMark)>;
    let mut lists: BTreeMap<(PartId, StaffId, u8), Marks> = BTreeMap::new();
    for (v, voice) in tl.voices.iter().enumerate() {
        for (e, ev) in voice.events.iter().enumerate() {
            if !first.contains(&(v, e)) {
                continue;
            }
            let (at, grace) = crate::posts::moment_of(ev);
            for (i, d) in ev.dirs.iter().enumerate() {
                if let DirKind::Pedal(m) = d.kind {
                    lists.entry(lane(ev.staff, m.pedal)).or_default().push((
                        (at, grace == 0, grace),
                        PedalAt::Event(v, e, i),
                        m,
                    ));
                }
            }
        }
    }
    for part in &tl.parts {
        for d in &part.dirs {
            if let DirKind::Pedal(m) = d.dir.kind {
                let Anchor::Time { staff, at, .. } = d.anchor;
                lists.entry(lane(staff, m.pedal)).or_default().push((
                    (at, true, 0),
                    PedalAt::Timed(d.seq),
                    m,
                ));
            }
        }
    }
    let out = |action: PedalAction, sign: bool| PedalOut {
        action,
        sign,
        line: true,
    };
    let mut plans: HashMap<PedalAt, Vec<PedalOut>> = HashMap::new();
    for (_, mut list) in lists {
        list.sort_by_key(|x| x.0);
        // The pedal down in the MusicXML: where its start is written, with a bracket line.
        let mut open: Option<(PedalAt, bool)> = None;
        let mut i = 0;
        while i < list.len() {
            let n = list[i..]
                .iter()
                .position(|x| x.0 != list[i].0)
                .unwrap_or(list.len() - i);
            let marks = &list[i..i + n];
            i += n;
            let first = marks[0].2;
            let stop = marks.iter().any(|x| x.2.action != PedalAction::Down);
            let start = marks.iter().any(|x| x.2.action != PedalAction::Up);
            let (up, press, change) = (PedalAction::Up, PedalAction::Down, PedalAction::Change);
            // A release that prints nothing: the end of a pedal LilyPond does not print as one.
            let hidden = PedalOut {
                action: up,
                sign: false,
                line: false,
            };
            let outs: Vec<PedalOut> = if first.style == PedalStyle::Text {
                let corda = first.pedal == Pedal::UnaCorda;
                match (stop, start, open.is_some()) {
                    (true, true, true) if corda => vec![out(change, true)],
                    (true, true, true) => vec![out(up, true), out(press, true)],
                    (true, true, false) => vec![out(press, false)],
                    (true, false, true) => vec![out(up, true)],
                    (false, true, true) if corda => vec![out(press, true)],
                    (false, true, true) => vec![out(up, false), out(press, true)],
                    (false, true, false) => vec![out(press, true)],
                    _ => Vec::new(),
                }
            } else {
                // Mixed prints "Ped." at a press without a release.
                let sign = first.style == PedalStyle::Mixed && start && !stop;
                match (stop, start, open) {
                    (true, true, Some((_, true))) => vec![out(change, true)],
                    (true, true, Some(_)) => vec![hidden, out(press, false)],
                    (true, true, None) => vec![out(press, false)],
                    (true, false, Some((_, true))) => vec![out(up, true)],
                    (true, false, Some(_)) => vec![hidden],
                    (false, true, Some((old, line))) => {
                        // The open bracket is dropped: its start keeps its sign, not its line.
                        if line {
                            if let Some(old) = plans.get_mut(&old) {
                                let mut fixed = Vec::new();
                                for o in old.drain(..) {
                                    match o.action {
                                        PedalAction::Down => {
                                            fixed.push(PedalOut { line: false, ..o })
                                        }
                                        PedalAction::Change => fixed.extend([
                                            out(up, true),
                                            PedalOut {
                                                action: press,
                                                sign: false,
                                                line: false,
                                            },
                                        ]),
                                        PedalAction::Up => fixed.push(o),
                                    }
                                }
                                *old = fixed;
                            }
                        }
                        vec![hidden, out(press, sign)]
                    }
                    (false, true, None) => vec![out(press, sign)],
                    _ => Vec::new(),
                }
            };
            if stop && !start {
                open = None;
            }
            // Each sign goes with a mark of its kind where there is one, in order.
            let mut given: Vec<Vec<PedalOut>> = vec![Vec::new(); marks.len()];
            let mut cur = 0;
            for o in outs {
                let fits = |a: PedalAction| match o.action {
                    PedalAction::Up => a != PedalAction::Down,
                    PedalAction::Down => a != PedalAction::Up,
                    PedalAction::Change => true,
                };
                if let Some(k) = (cur..marks.len()).find(|k| {
                    fits(marks[*k].2.action) && given[*k].iter().all(|g| g.action != o.action)
                }) {
                    cur = k;
                }
                given[cur].push(o);
            }
            for (k, g) in given.into_iter().enumerate() {
                if g.iter().any(|o| o.action != PedalAction::Up) {
                    open = Some((marks[k].1, first.style != PedalStyle::Text));
                }
                plans.insert(marks[k].1, g);
            }
        }
    }
    plans
}

/// The octave-shift brackets LilyPond engraves, by the `seq` of each `\ottava`. The ottava
/// belongs to the staff (its engraver lives there): the staff's `\ottava`s in time order, from
/// any voice, one per moment (two voices setting it at one moment set it once). Each ends the
/// open bracket and, unless it is `\ottava #0`, starts a new one with its own label: also one
/// that restates the shift in force, and one straight to another shift. A bracket still open at
/// the end runs to the end of the music: a stop is added there.
fn engrave_ottavas(tl: &mut Timeline) -> R<HashMap<usize, OttavaPlan>> {
    let mut plans = HashMap::new();
    let mut next_seq = tl
        .parts
        .iter()
        .flat_map(|p| p.dirs.iter().map(|d| d.seq))
        .max()
        .map_or(0, |s| s + 1);
    let mut id = 0usize;
    for p in 0..tl.parts.len() {
        let mut list = Vec::new();
        for (i, d) in tl.parts[p].dirs.iter().enumerate() {
            if !matches!(d.dir.kind, DirKind::OctaveShift(..)) {
                continue;
            }
            let Anchor::Time { staff, at, .. } = d.anchor;
            // Grace notes share the main note's beat. Remaining written grace time
            // distinguishes settings either side of one, also in simultaneous voices.
            let grace = std::cmp::Reverse(tl.staff_command_grace_time(d.seq, staff, at)?);
            list.push((staff, at, grace, d.seq, i));
        }
        list.sort();
        // Per staff: the open bracket (id, size, index of its start).
        let mut open: HashMap<StaffId, (usize, u32, usize)> = HashMap::new();
        let dirs = &tl.parts[p].dirs;
        let voice_of = |i: usize| {
            let Anchor::Time { voice, .. } = dirs[i].anchor;
            voice
        };
        for moment in list.chunk_by(|a, b| (a.0, a.1, a.2) == (b.0, b.1, b.2)) {
            // Simultaneous voices share a bracket. Within the first voice, successive
            // settings at the same beat take effect in written order. A stop followed
            // immediately by another level starts the new bracket on that beat.
            let voice = voice_of(moment[0].4);
            let &(staff, _, _, seq, i) = moment
                .iter()
                .rfind(|entry| voice_of(entry.4) == voice)
                .expect("the first voice has a setting at this moment");
            let DirKind::OctaveShift(ty, size) = dirs[i].dir.kind else {
                unreachable!()
            };
            let mut plan = OttavaPlan::default();
            if let Some((o, osize, _)) = open.remove(&staff) {
                plan.stop = Some((o, osize));
            }
            if ty != "stop" {
                id += 1;
                plan.start = Some((id, ty, size));
                open.insert(staff, (id, size, i));
            }
            plans.insert(seq, plan);
        }
        let mut ends: Vec<_> = open.into_iter().collect();
        ends.sort();
        for (staff, (o, size, i)) in ends {
            let Anchor::Time { voice, .. } = tl.parts[p].dirs[i].anchor;
            let end = tl.end;
            tl.parts[p].dirs.push(TimedDir {
                dir: DirEv {
                    kind: DirKind::OctaveShift("stop", size),
                    placement: Some("above"),
                    src: None,
                    tag: None,
                },
                anchor: Anchor::Time {
                    staff,
                    voice,
                    at: end,
                },
                seq: next_seq,
            });
            plans.insert(
                next_seq,
                OttavaPlan {
                    stop: Some((o, size)),
                    start: None,
                },
            );
            next_seq += 1;
        }
    }
    Ok(plans)
}

/// A visible rest ends the engraved slur at the preceding note, when that note belongs
/// to the slur. Spacers keep their own endpoints as hidden MusicXML notes: moving a stop
/// backwards can shorten the span or even put it before its start.
fn move_slur_stops_off_rests(tl: &mut Timeline) {
    for voice in &mut tl.voices {
        let evs = &mut voice.events;
        for i in 0..evs.len() {
            if !matches!(evs[i].kind, EvKind::Rest { .. }) {
                continue;
            }
            let stops: Vec<u32> = evs[i]
                .marks
                .iter()
                .filter_map(|m| match m {
                    Mark::Slur(Side::Stop, n) => Some(*n),
                    _ => None,
                })
                .collect();
            if stops.is_empty() {
                continue;
            }
            for n in stops {
                let Some(start) = (0..i)
                    .rev()
                    .find(|j| evs[*j].marks.contains(&Mark::Slur(Side::Start, n)))
                else {
                    continue;
                };
                let Some(p) = (start..i)
                    .rev()
                    .find(|j| matches!(evs[*j].kind, EvKind::Note(_)) && evs[*j].grace.is_none())
                else {
                    continue;
                };
                evs[i].marks.retain(|m| *m != Mark::Slur(Side::Stop, n));
                evs[p].marks.push(Mark::Slur(Side::Stop, n));
            }
        }
        // A slur that starts and stops on the same note draws nothing.
        for e in evs.iter_mut() {
            loop {
                let degenerate = e.marks.iter().enumerate().find_map(|(a, m)| match m {
                    Mark::Slur(Side::Start, n) => e.marks[a + 1..]
                        .iter()
                        .position(|x| *x == Mark::Slur(Side::Stop, *n))
                        .map(|b| (a, a + 1 + b)),
                    _ => None,
                });
                match degenerate {
                    Some((a, b)) => {
                        e.marks.remove(b);
                        e.marks.remove(a);
                    }
                    None => break,
                }
            }
        }
    }
}

/// The timeline as the measures are written from it: spacer voices dissolved, marks lettered,
/// slur stops moved off rests, ties paired. Refuses a score without notes or rests.
/// Instrument changes up to a part's first note set how it starts; a change to the
/// instrument already playing is dropped.
fn settle_instruments(tl: &mut Timeline) {
    for p in 0..tl.parts.len() {
        if tl.parts[p].changes.is_empty() {
            continue;
        }
        let first = tl
            .voices
            .iter()
            .filter(|v| v.part == p)
            .flat_map(|v| v.events.iter().filter(|e| is_sounding(e)).map(|e| e.onset))
            .min();
        let part = &mut tl.parts[p];
        let changes = std::mem::take(&mut part.changes);
        for c in changes {
            if first.is_none_or(|f| c.at <= f) {
                part.name = c.name;
                part.abbr = c.abbr;
                part.midi = c.midi;
                continue;
            }
            let same = match part.changes.last() {
                Some(l) => (&l.name, &l.midi) == (&c.name, &c.midi),
                None => (&part.name, &part.midi) == (&c.name, &c.midi),
            };
            if !same {
                part.changes.push(c);
            }
        }
    }
}

pub fn prepare(tl: &mut Timeline) -> R<()> {
    settle_instruments(tl);
    silence_null_voices(tl);
    dissolve(tl);
    resolve_marks(tl);
    number_wedges(tl)?;
    move_slur_stops_off_rests(tl);
    resolve_ties(tl)?;
    if !tl.voices.iter().any(|v| v.events.iter().any(is_sounding)) {
        return Err(ExportError::unsupported("the score has no notes"));
    }
    Ok(())
}

/// `start_tempo`: the tempo the MIDI starts with (`playback::start_tempo`), in quarters per
/// minute.
pub fn build(
    mut tl: Timeline,
    extra_lengths: &[Q],
    spans: Option<&Spans>,
    start_tempo: f64,
) -> R<Built> {
    engrave_slurs(&mut tl);
    engrave_trills(&mut tl);
    // A bar line of MusicXML holds one ending, each stopping before the next starts: endings
    // inside an ending (the gate's `alternative:nested`) cannot be written.
    if nested_endings(&tl) {
        return Err(ExportError::unsupported("endings inside an ending"));
    }
    prepare(&mut tl)?;
    let ottavas = engrave_ottavas(&mut tl)?;
    let ms = measures::grid(&tl)?;
    let pieces: Vec<Vec<Piece>> = tl
        .voices
        .iter()
        .map(|v| pieces_of(v, &ms))
        .collect::<R<_>>()?;
    number_voices(&mut tl, &pieces);

    // Divisions: every duration and onset in quarters must be an integer count.
    let mut divisions: i128 = 1;
    let mut add_den = |q: Q| -> R<()> {
        let x = quarters(q)?;
        divisions = lcm(divisions, x.den())?;
        if divisions > MAX_DIVISIONS {
            return Err(ExportError::limit("durations need too fine a division"));
        }
        Ok(())
    };
    for (v, ps) in pieces.iter().enumerate() {
        for p in ps {
            add_den(p.dur)?;
            add_den(p.onset.sub(ms[p.measure].start)?)?;
        }
        let _ = v;
    }
    for m in &ms {
        add_den(m.len()?)?;
    }
    for part in &tl.parts {
        for d in &part.dirs {
            let Anchor::Time { at, .. } = &d.anchor;
            let m = measures::find(&ms, *at);
            add_den(at.sub(ms[m].start)?)?;
        }
    }
    for l in extra_lengths {
        add_den(*l)?;
    }
    for h in &tl.harmonies {
        add_den(h.at.sub(ms[measures::find(&ms, h.at)].start)?)?;
    }
    for f in &tl.figures {
        let m = &ms[measures::find(&ms, f.at)];
        add_den(f.at.sub(m.start)?)?;
        add_den(f.dur)?;
        add_den(m.end.sub(f.at)?)?;
    }

    let mut cx = Ctx {
        tl: &tl,
        ms: &ms,
        pieces: &pieces,
        divisions,
        spans,
        beams: HashMap::new(),
        beam_ends: HashMap::new(),
        tuplet_ends: HashMap::new(),
        accidentals: HashMap::new(),
        arpeggios: HashMap::new(),
        events: Vec::new(),
        objects: Vec::new(),
        moved: HashMap::new(),
        start_tempo: (!metronome_at_start(&tl)).then_some(start_tempo),
        numbers: Numbers::default(),
        pedals: engrave_pedals(&tl, &pieces),
        ottavas,
    };
    for (v, at, off) in &tl.moved_attach {
        cx.moved.entry(*v).or_default().push((*at, *off));
    }
    compute_accidentals(&mut cx)?;
    compute_arpeggios(&mut cx);
    for (v, ps) in pieces.iter().enumerate() {
        for (k, p) in ps.iter().enumerate() {
            let ev = &tl.voices[v].events[p.ev];
            // LilyPond's bracket runs from the first to the last note or rest; spacers
            // have none to hold it.
            if matches!(ev.kind, EvKind::Skip) {
                continue;
            }
            for t in &ev.tuplets {
                if t.id == 0 {
                    continue;
                }
                cx.tuplet_ends
                    .entry(t.id)
                    .and_modify(|e| e.1 = (v, k))
                    .or_insert(((v, k), (v, k)));
            }
        }
        compute_beams(&mut cx, v)?;
    }

    let mut root = El::new("score-partwise").attr("version", "4.0");
    header(&tl, &mut root);
    root.push(part_list(&tl));
    let mut srcmap_parts = Vec::new();
    let mut parts = Vec::with_capacity(tl.parts.len());
    for (p, part) in tl.parts.iter().enumerate() {
        srcmap_parts.push(
            json!({"name": part.name.clone().unwrap_or_default(), "staves": part.staves.len()}),
        );
        parts.push(write_part(&mut cx, p)?);
    }
    pad_short_measures(&cx, &mut parts)?;
    for (el, _) in parts {
        root.push(el);
    }
    let events = std::mem::take(&mut cx.events);
    let objects = std::mem::take(&mut cx.objects);
    let srcmap = json!({
        "v": 1,
        "positions_valid": spans.is_some(),
        "parts": srcmap_parts,
        "events": events,
        "objects": objects,
        "header": spans.map(|s| s.header()).unwrap_or_else(|| Value::Object(Map::new())),
    });
    Ok(Built { root, srcmap })
}

/// A `\tempo` with a metronome value stands at the very start (the MIDI then starts with it).
fn metronome_at_start(tl: &Timeline) -> bool {
    tl.parts.iter().flat_map(|p| &p.dirs).any(|d| {
        let Anchor::Time { at, .. } = d.anchor;
        at.is_zero()
            && matches!(
                d.dir.kind,
                DirKind::Tempo {
                    unit: Some(_),
                    bpm: Some(_),
                    ..
                }
            )
    })
}

fn compute_beams(cx: &mut Ctx, v: VoiceId) -> R<()> {
    let tl = cx.tl;
    let ps = &cx.pieces[v];
    let voice = &tl.voices[v];
    let mut run: Vec<usize> = Vec::new();
    let mut grace_run: Vec<usize> = Vec::new();
    let mut manual = false;
    let mut shortest = Q::ZERO;
    let mut current_measure = usize::MAX;
    let changes = context_changes(voice);
    let mut voice_end: Option<Q> = None;
    for p in ps.iter().filter(|p| voice.events[p.ev].grace.is_none()) {
        voice_end = Some(p.onset.add(p.dur)?);
    }
    let mut run_last = Q::ZERO;
    // LilyPond prints no automatic beam that is still open where its Voice context ends,
    // unless the beam would end at that moment anyway.
    let survives = |run: &[usize], at: Q, shortest: Q, cx: &Ctx| -> R<bool> {
        let Some(&k) = run.last() else {
            return Ok(true);
        };
        let m = &cx.ms[ps[k].measure];
        if at >= m.end {
            return Ok(true);
        }
        notation::beam_ends_at(
            m.position(at)?,
            shortest,
            m.sig_at(at),
            cx.tl.beat_rule_at(at),
        )
    };
    let flush = |run: &mut Vec<usize>, cx: &mut Ctx| {
        // A manual beam carries the rests inside it, but neither ends on one.
        while run.last().is_some_and(|k| {
            let ev = &cx.tl.voices[v].events[cx.pieces[v][*k].ev];
            matches!(ev.kind, EvKind::Rest { .. })
        }) {
            run.pop();
        }
        if run.len() > 1 {
            let counts: Vec<u32> = run
                .iter()
                .map(|k| cx.pieces[v][*k].written.map(|w| w.ty.beams()).unwrap_or(0))
                .collect();
            for (k, states) in run.iter().zip(notation::beam_states(&counts)) {
                cx.beams.insert((v, *k), states);
            }
            cx.beam_ends.insert((v, run[0]), (v, run[run.len() - 1]));
        }
        run.clear();
    };
    for (k, p) in ps.iter().enumerate() {
        let e = &voice.events[p.ev];
        if !run.is_empty() {
            let i = changes.partition_point(|c| c.0 <= run_last);
            if let Some(&(at, ends)) = changes.get(i).filter(|c| c.0 <= p.onset) {
                if ends && !manual && !survives(&run, at, shortest, cx)? {
                    run.clear();
                }
                flush(&mut run, cx);
                manual = false;
            }
        }
        if p.measure != current_measure {
            flush(&mut run, cx);
            flush(&mut grace_run, cx);
            current_measure = p.measure;
            manual = false;
        }
        let beams = p.written.map(|w| w.ty.beams()).unwrap_or(0);
        let is_note = matches!(e.kind, EvKind::Note(_));
        if e.grace.is_some() {
            if is_note && beams > 0 && p.measure == current_measure {
                grace_run.push(k);
                // A beamed grace group cuts the beam it sits in; a single grace note does not.
                if grace_run.len() == 2 {
                    flush(&mut run, cx);
                }
            } else {
                flush(&mut grace_run, cx);
            }
            continue;
        }
        flush(&mut grace_run, cx);
        run_last = p.onset;
        if e.manual_beam == Some(Side::Start) && is_note && p.first {
            flush(&mut run, cx);
            manual = true;
        }
        // LilyPond's manual beams run over rests; automatic ones end at them.
        if manual
            && !run.is_empty()
            && beams > 0
            && matches!(e.kind, EvKind::Rest { measure: false, .. })
        {
            run.push(k);
            if e.manual_beam == Some(Side::Stop) && p.last {
                flush(&mut run, cx);
                manual = false;
            }
            continue;
        }
        if !is_note || beams == 0 || e.tremolo_beams.is_some() {
            flush(&mut run, cx);
            manual = false;
            continue;
        }
        if !manual {
            if !e.auto_beam {
                flush(&mut run, cx);
                continue;
            }
            let m = &cx.ms[p.measure];
            let pos = m.position(p.onset)?;
            let sig = m.sig_at(p.onset);
            let rule = tl.beat_rule_at(p.onset);
            let len = p.dur;
            // The beam ends before this note if it would for the shortest length so far or,
            // when this note is shorter, for this note's length.
            let mut shorter = false;
            if run.is_empty() {
                shortest = len;
            } else {
                let before = shortest;
                if len < shortest {
                    shortest = len;
                    shorter = true;
                }
                if notation::beam_ends_at(pos, shortest, sig, rule)?
                    || shorter && notation::beam_ends_at(pos, before, sig, rule)?
                {
                    flush(&mut run, cx);
                    shortest = len;
                    shorter = false;
                }
            }
            run.push(k);
            if shorter {
                // A shorter note regroups the beam it joins: the beam is cut before every
                // note where a beam of the shorter length ends, and its last part goes on.
                let mut from = 0;
                for i in 1..run.len() {
                    let at = m.position(cx.pieces[v][run[i]].onset)?;
                    if notation::beam_ends_at(at, shortest, sig, rule)? {
                        let mut part = run[from..i].to_vec();
                        flush(&mut part, cx);
                        from = i;
                    }
                }
                run.drain(..from);
            }
        } else {
            run.push(k);
        }
        if manual && e.manual_beam == Some(Side::Stop) && p.last {
            flush(&mut run, cx);
            manual = false;
        }
    }
    if let Some(end) = voice_end {
        if !manual && !survives(&run, end, shortest, cx)? {
            run.clear();
        }
    }
    flush(&mut run, cx);
    flush(&mut grace_run, cx);
    Ok(())
}

fn header(tl: &Timeline, root: &mut El) {
    let h = &tl.header;
    let title = h.get("title");
    let piece = h.get("piece");
    let opus = h.get("opus");
    let (work_title, movement) = match (&title, &piece) {
        (Some(t), Some(p)) => (Some(t.clone()), Some(p.clone())),
        (Some(t), None) => (None, Some(t.clone())),
        (None, Some(p)) => (None, Some(p.clone())),
        (None, None) => (None, None),
    };
    if work_title.is_some() || opus.is_some() {
        let mut work = El::new("work");
        if let Some(o) = &opus {
            work.push(El::text("work-number", o.clone()));
        }
        if let Some(t) = &work_title {
            work.push(El::text("work-title", t.clone()));
        }
        root.push(work);
    }
    if let Some(m) = &movement {
        root.push(El::text("movement-title", m.clone()));
    }
    let mut ident = El::new("identification");
    for (field, kind) in [
        ("composer", "composer"),
        ("arranger", "arranger"),
        ("poet", "lyricist"),
        ("lyricist", "lyricist"),
    ] {
        if let Some(v) = h.get(field) {
            ident.push(El::text("creator", v).attr("type", kind));
        }
    }
    if let Some(v) = h.get("copyright") {
        ident.push(El::text("rights", v));
    }
    // Printed accidentals and beams are written wherever they print (LilyPond's rules);
    // stems and system breaks only where LilyPond forces them, so they are not claimed.
    let mut encoding = El::new("encoding");
    encoding.push(El::text("software", "Ariolos"));
    for element in ["accidental", "beam"] {
        encoding.push(
            El::new("supports")
                .attr("element", element)
                .attr("type", "yes"),
        );
    }
    ident.push(encoding);
    let misc_fields: Vec<(&str, String)> = ["dedication", "meter", "instrument", "subsubtitle"]
        .iter()
        .filter(|f| **f != "subsubtitle")
        .filter_map(|f| h.get(f).map(|v| (*f, v)))
        .collect();
    if !misc_fields.is_empty() {
        let mut misc = El::new("miscellaneous");
        for (name, v) in misc_fields {
            misc.push(El::text("miscellaneous-field", v).attr("name", name));
        }
        ident.push(misc);
    }
    root.push(ident);
    root.push(defaults());
    // Header credits where LilyPond's titles stand: the title (22 pt) and subtitles centred
    // at the top, composer and arranger right, poet left and the piece (the movement) left
    // above the first system (12 pt); `(column, tenths below the top margin, size)`, a column
    // 0 at the left margin, 1 at the right one.
    let credit = |ty: &str, words: String, justify: &str, (column, down, size): Pos| {
        let x = PAGE_MARGIN + (PAGE_WIDTH - 2.0 * PAGE_MARGIN) * column;
        let y = PAGE_HEIGHT - PAGE_MARGIN - down;
        El::new("credit")
            .attr("page", "1")
            .child(El::text("credit-type", ty.to_string()))
            .child(
                El::text("credit-words", words)
                    .attr("default-x", decimals(x))
                    .attr("default-y", decimals(y))
                    .attr("font-size", size.to_string())
                    .attr("justify", justify.to_string())
                    .attr("valign", "top"),
            )
    };
    if let Some(t) = &title {
        root.push(credit("title", t.clone(), "center", (0.5, 0.0, 22)));
    }
    // A subsubtitle one 12-point line (about 24 tenths) under the subtitle.
    let mut down = 40.0;
    for f in ["subtitle", "subsubtitle"] {
        if let Some(v) = h.get(f) {
            root.push(credit("subtitle", v, "center", (0.5, down, 12)));
            down += 24.0;
        }
    }
    if let Some(v) = h.get("composer") {
        root.push(credit("composer", v, "right", (1.0, 80.0, 12)));
    }
    if let Some(v) = h.get("arranger") {
        root.push(credit("arranger", v, "right", (1.0, 110.0, 12)));
    }
    if let Some(v) = h.get("poet").or_else(|| h.get("lyricist")) {
        root.push(credit("lyricist", v, "left", (0.0, 80.0, 12)));
    }
    if let (Some(_), Some(p)) = (&title, &piece) {
        root.push(credit("subtitle", p.clone(), "left", (0.0, 110.0, 12)));
    }
}

/// A credit's place: column across the page, tenths below the top margin, font size.
type Pos = (f64, f64, u32);

// The page in tenths: LilyPond's default staff (7 mm, 40 tenths) on A4 (210 x 297 mm), 10 mm
// margins.
const PAGE_WIDTH: f64 = 1200.0;
const PAGE_HEIGHT: f64 = 1697.14;
const PAGE_MARGIN: f64 = 57.14;

/// At most two decimals, without trailing zeros.
fn decimals(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Scaling and page layout.
fn defaults() -> El {
    let mut margins = El::new("page-margins").attr("type", "both");
    for side in ["left-margin", "right-margin", "top-margin", "bottom-margin"] {
        margins.push(El::text(side, decimals(PAGE_MARGIN)));
    }
    El::new("defaults")
        .child(
            El::new("scaling")
                .child(El::text("millimeters", "7"))
                .child(El::text("tenths", "40")),
        )
        .child(
            El::new("page-layout")
                .child(El::text("page-height", decimals(PAGE_HEIGHT)))
                .child(El::text("page-width", decimals(PAGE_WIDTH)))
                .child(margins),
        )
}

use ariolos_gm as gm;

/// MusicXML numbers the 128 program changes starting at one.
pub(crate) fn midi_program(name: &str) -> Option<u32> {
    gm::PROGRAMS
        .iter()
        .position(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|index| index as u32 + 1)
}

/// The MusicXML sound id of a `midiInstrument` name: its program's id, and for two
/// percussion names that are no General MIDI program the id of that instrument.
fn midi_sound(name: &str) -> Option<&'static str> {
    if name.eq_ignore_ascii_case("bass drum") {
        return Some("drum.bass-drum");
    }
    if name.eq_ignore_ascii_case("crash cymbals") {
        return Some("metal.cymbal.crash");
    }
    gm::PROGRAMS[midi_program(name)? as usize - 1].1
}

#[test]
fn programs_and_sounds_follow_the_shared_table_whatever_the_case() {
    for (index, (name, sound)) in gm::PROGRAMS.iter().enumerate() {
        let upper = name.to_ascii_uppercase();
        assert_eq!(midi_program(&upper), Some(index as u32 + 1), "{name}");
        assert_eq!(midi_sound(&upper), *sound, "{name}");
    }
    assert_eq!(midi_program("electric piano 2"), Some(6));
    assert_eq!(midi_program("rock organ"), Some(19));
    assert_eq!(midi_program("gunshot"), Some(128));
    assert_eq!(midi_program("bass drum"), None);
    assert_eq!(midi_sound("BASS DRUM"), Some("drum.bass-drum"));
    assert_eq!(midi_sound("unknown"), None);
}

/// A score instrument: name and MIDI instrument.
type Instrument = (Option<String>, Option<String>);

/// Score instruments of a melodic part: the starting one, then each instrument a change
/// brings in, once each. Empty for a named part without a MIDI instrument or changes: the
/// MIDI plays it on the piano, but importers choose its sound by the name (an unnamed one
/// gets the piano, see [`written_program`]).
fn part_instruments(part: &Part) -> Vec<Instrument> {
    if part.midi.is_none() && part.changes.is_empty() && named(&part.name) {
        return Vec::new();
    }
    let mut out = vec![(part.name.clone(), part.midi.clone())];
    for c in &part.changes {
        let key = (c.name.clone(), c.midi.clone());
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// Index into [`part_instruments`] of the instrument playing at moment `t`.
fn instrument_at(part: &Part, t: Q) -> usize {
    let Some(c) = part.changes.iter().rev().find(|c| c.at <= t) else {
        return 0;
    };
    let key = (c.name.clone(), c.midi.clone());
    part_instruments(part)
        .iter()
        .position(|k| *k == key)
        .unwrap_or(0)
}

/// An instrument name that names something (importers choose a sound by it).
fn named(name: &Option<String>) -> bool {
    name.as_deref().is_some_and(|n| !n.trim().is_empty())
}

/// The General MIDI program (1-128) written for an instrument of a part on `route`: the one
/// the MIDI plays it with (piano for an unknown MIDI instrument, the standard kit on the drum
/// channel). Without a MIDI instrument the MIDI plays the piano too, but only an unnamed
/// instrument says so; a named one is left to importers, which choose its sound by the name.
fn written_program(route: Route, (name, midi): &Instrument) -> Option<u32> {
    if route.channel == DRUM_CHANNEL {
        return Some(1);
    }
    match midi.as_deref() {
        Some(m) => Some(midi_program(m).unwrap_or(1)),
        None => (!named(name)).then_some(1),
    }
}

/// The `<midi-device>` naming the port of a part the MIDI plays on a port of its own (one of
/// several parts sharing a channel); MusicXML numbers ports 1 to 16.
fn midi_device(id: &str, route: Route) -> Option<El> {
    (1..16).contains(&route.port).then(|| {
        El::new("midi-device")
            .attr("id", id.to_string())
            .attr("port", (route.port + 1).to_string())
    })
}

fn part_list(tl: &Timeline) -> El {
    let mut list = El::new("part-list");
    let mut groups: Vec<(usize, &Group)> = tl.groups.iter().enumerate().collect();
    // Outer groups first at the same start part.
    groups.sort_by(|a, b| a.1.first.cmp(&b.1.first).then(b.1.end.cmp(&a.1.end)));
    let mut numbers: HashMap<usize, u32> = HashMap::new();
    let mut active: Vec<(usize, u32)> = Vec::new();
    // Channels and programs as the MIDI plays the parts.
    let routes = playback::routes(tl);
    for (p, part) in tl.parts.iter().enumerate() {
        let route = routes[p];
        let channel = (route.channel + 1).to_string();
        // Close groups ending before this part.
        for (gi, g) in &groups {
            if g.first == p {
                let n = (1..)
                    .find(|n| !active.iter().any(|(_, m)| m == n))
                    .unwrap_or(1);
                active.push((*gi, n));
                numbers.insert(*gi, n);
                let mut el = El::new("part-group")
                    .attr("type", "start")
                    .attr("number", n.to_string());
                if let Some(name) = &g.name {
                    el.push(El::text("group-name", name.clone()));
                }
                if let Some(a) = &g.abbr {
                    el.push(El::text("group-abbreviation", a.clone()));
                }
                el.push(El::text("group-symbol", g.symbol));
                let barline = if g.barline { "yes" } else { "no" };
                el.push(El::text("group-barline", barline));
                list.push(el);
            }
        }
        let id = format!("P{}", p + 1);
        let mut sp = El::new("score-part").attr("id", id.clone());
        sp.push(El::text("part-name", part.name.clone().unwrap_or_default()));
        if let Some(a) = &part.abbr {
            sp.push(El::text("part-abbreviation", a.clone()));
        }
        let drums = drums_used(tl, p);
        if !drums.is_empty() {
            // A mixed kit must not label every member as the staff's one instrument.
            let kit_sound = match (drums.len(), &part.midi) {
                (1, Some(m)) => midi_sound(m),
                _ => None,
            };
            for (name, key) in &drums {
                let mut si = El::new("score-instrument")
                    .attr("id", format!("{id}-I{key}"))
                    .child(El::text("instrument-name", *name));
                if let Some(sound) = kit_sound {
                    si.push(El::text("instrument-sound", sound));
                }
                sp.push(si);
            }
            for (_, key) in &drums {
                let inst = format!("{id}-I{key}");
                if let Some(d) = midi_device(&inst, route) {
                    sp.push(d);
                }
                sp.push(
                    El::new("midi-instrument")
                        .attr("id", inst)
                        .child(El::text("midi-channel", channel.clone()))
                        .child(El::text(
                            "midi-unpitched",
                            (u32::from(*key) + 1).to_string(),
                        )),
                );
            }
        } else {
            let insts = part_instruments(part);
            for (i, (name, m)) in insts.iter().enumerate() {
                // The starting instrument is named by its MIDI instrument, a changed one by
                // the name it brings.
                let label = if i == 0 {
                    m.clone().or_else(|| name.clone())
                } else {
                    name.clone().or_else(|| m.clone())
                };
                let mut si = El::new("score-instrument")
                    .attr("id", format!("{id}-I{}", i + 1))
                    .child(El::text("instrument-name", label.unwrap_or_default()));
                // Without a MIDI instrument the MIDI plays the piano: said for an unnamed
                // instrument only (see `written_program`).
                let sound = match m.as_deref() {
                    Some(m) => midi_sound(m),
                    None => (route.channel != DRUM_CHANNEL && !named(name))
                        .then_some(gm::PROGRAMS[0].1)
                        .flatten(),
                };
                if let Some(sound) = sound {
                    si.push(El::text("instrument-sound", sound));
                }
                sp.push(si);
            }
            for (i, instrument) in insts.iter().enumerate() {
                let inst = format!("{id}-I{}", i + 1);
                if let Some(d) = midi_device(&inst, route) {
                    sp.push(d);
                }
                let mut mi = El::new("midi-instrument")
                    .attr("id", inst)
                    .child(El::text("midi-channel", channel.clone()));
                if let Some(prog) = written_program(route, instrument) {
                    mi.push(El::text("midi-program", prog.to_string()));
                }
                sp.push(mi);
            }
        }
        list.push(sp);
        for (gi, g) in &groups {
            if g.end == p + 1 {
                if let Some(n) = numbers.get(gi) {
                    list.push(
                        El::new("part-group")
                            .attr("type", "stop")
                            .attr("number", n.to_string()),
                    );
                    active.retain(|(x, _)| x != gi);
                }
            }
        }
    }
    list
}

/// Drums played in a part, by MIDI key.
fn drums_used(tl: &Timeline, p: PartId) -> Vec<(&'static str, u8)> {
    let mut out: Vec<(&'static str, u8)> = Vec::new();
    for v in tl.voices.iter().filter(|v| v.part == p) {
        for e in &v.events {
            if let EvKind::Note(hs) = &e.kind {
                for h in hs {
                    if let Some((name, Some(key), _)) = h.drum {
                        if !out.iter().any(|(_, k)| *k == key) {
                            out.push((name, key));
                        }
                    }
                }
            }
        }
    }
    out.sort_by_key(|(_, k)| *k);
    out
}

/// `<clef>`; `hidden` for a staff whose clef LilyPond does not print (`Staff::clef_hidden`).
fn clef_el(c: &Clef, number: Option<u32>, hidden: bool) -> El {
    let mut el = El::new("clef");
    if let Some(n) = number {
        el.set_attr("number", n.to_string());
    }
    if hidden {
        el.set_attr("print-object", "no");
    }
    el.push(El::text("sign", c.sign));
    if let Some(l) = c.line {
        el.push(El::text("line", l.to_string()));
    }
    if c.octave != 0 {
        el.push(El::text("clef-octave-change", c.octave.to_string()));
    }
    el
}

/// `<key>`, with `<cancel>` (the old key's fifths) where LilyPond prints cancellation
/// naturals: the old key alters a step the new key leaves natural or alters otherwise.
fn key_el(k: &Key, prev: Option<Key>, number: Option<u32>) -> El {
    let mut el = El::new("key");
    if let Some(n) = number {
        el.set_attr("number", n.to_string());
    }
    if let Some(old) = prev {
        let (was, now) = (
            notation::key_alters(old.fifths),
            notation::key_alters(k.fifths),
        );
        if was.iter().zip(now).any(|(w, n)| *w != 0 && *w != n) {
            el.push(El::text("cancel", old.fifths.to_string()));
        }
    }
    el.push(El::text("fifths", k.fifths.to_string()));
    el.push(El::text("mode", k.mode));
    el
}

fn time_el(sig: TimeSig) -> El {
    let mut el = El::new("time");
    if !sig.numeric {
        match (sig.num, sig.den) {
            (4, 4) => el.set_attr("symbol", "common"),
            (2, 2) => el.set_attr("symbol", "cut"),
            _ => {}
        }
    }
    el.push(El::text("beats", sig.num.to_string()));
    el.push(El::text("beat-type", sig.den.to_string()));
    el
}

fn transpose_el(t: &Transp, number: Option<u32>) -> El {
    let mut el = El::new("transpose");
    if let Some(n) = number {
        el.set_attr("number", n.to_string());
    }
    el.push(El::text("diatonic", t.diatonic.to_string()));
    el.push(El::text("chromatic", t.chromatic.to_string()));
    if t.octave != 0 {
        el.push(El::text("octave-change", t.octave.to_string()));
    }
    el
}

/// The clef of a staff before any `\clef`: LilyPond's treble clef, percussion on a drum staff.
fn default_clef(staff: &Staff) -> Clef {
    if staff.drum {
        Clef {
            sign: "percussion",
            line: None,
            octave: 0,
        }
    } else {
        Clef {
            sign: "G",
            line: Some(2),
            octave: 0,
        }
    }
}

/// The sequence number of the per-staff attribute in force at a moment.
fn last_seq<T>(list: &[(Q, usize, T)], at: Q) -> Option<usize> {
    list.iter()
        .filter(|(t, _, _)| *t <= at)
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, s, _)| *s)
}

/// The value of a per-staff attribute in force at a moment.
fn last_at<T: Clone>(list: &[(Q, usize, T)], at: Q) -> Option<T> {
    list.iter()
        .filter(|(t, _, _)| *t <= at)
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, _, v)| v.clone())
}

struct WrittenClef<'a> {
    at: Q,
    seq: usize,
    clef: &'a Clef,
    grace_time: Q,
    follows_grace: bool,
}

/// Staff changes from parallel voices arrive in source order. Sort them by their
/// musical position, including the time within a group of simultaneous grace notes.
fn staff_grace_lengths(tl: &Timeline, part: PartId) -> R<HashMap<(StaffId, Q), Q>> {
    let mut longest = HashMap::<(StaffId, Q), Q>::new();
    for voice in tl.voices.iter().filter(|v| v.part == part) {
        let mut lengths = HashMap::<(StaffId, Q), Q>::new();
        // The grace notes of a voice that visits the staff do not come before the clef that the
        // staff's own voices write at the same moment.
        for e in voice.events.iter().filter(|e| e.staff == voice.home) {
            if let Some(g) = e.grace.filter(|g| !g.after) {
                let total = lengths.entry((e.staff, e.onset)).or_insert(Q::ZERO);
                *total = total.add(g.length)?;
            }
        }
        for (at, len) in lengths {
            let total = longest.entry(at).or_insert(Q::ZERO);
            *total = (*total).max(len);
        }
    }
    Ok(longest)
}

fn written_clefs<'a>(
    tl: &'a Timeline,
    staff: StaffId,
    longest: &HashMap<(StaffId, Q), Q>,
) -> R<Vec<WrittenClef<'a>>> {
    let mut clefs = Vec::new();
    for &(at, seq, ref clef) in &tl.staves[staff].clefs {
        let grace_time = tl.staff_command_grace_time(seq, staff, at)?;
        let follows_grace = longest
            .get(&(staff, at))
            .is_some_and(|&first| grace_time < first);
        clefs.push(WrittenClef {
            at,
            seq,
            clef,
            grace_time,
            follows_grace,
        });
    }
    clefs.sort_by_key(|c| (c.at, std::cmp::Reverse(c.grace_time), c.seq));
    Ok(clefs)
}

/// One part, and per measure the furthest point its voices reach and the position the last
/// one ends at (`pad_short_measures`).
fn write_part(cx: &mut Ctx, p: PartId) -> R<(El, Vec<(Q, Q)>)> {
    let tl = cx.tl;
    let ms = cx.ms;
    let part = &tl.parts[p];
    let staves = &part.staves;
    let multi = staves.len() > 1;
    let mut el = El::new("part").attr("id", format!("P{}", p + 1));
    cx.numbers = Numbers::default();

    let (voices, by_measure) = written_pieces(tl, cx.pieces, p);
    let grace_lengths = staff_grace_lengths(tl, p)?;
    let clefs = staves
        .iter()
        .map(|&s| written_clefs(tl, s, &grace_lengths))
        .collect::<R<Vec<_>>>()?;

    // Timed directions per measure, assigned to a voice.
    let mut timed: HashMap<usize, Vec<(Option<VoiceId>, Insert)>> = HashMap::new();
    for d in &part.dirs {
        let Anchor::Time { staff, voice, at } = &d.anchor;
        let at_end = matches!(
            d.dir.kind,
            DirKind::Form { end: true, .. } | DirKind::Signs { end: true, .. }
        );
        let m = if (*at == tl.end || at_end) && !at.is_zero() {
            measures::find_ending(ms, *at)
        } else {
            measures::find(ms, *at)
        };
        let has = |v: &VoiceId| by_measure.contains_key(&(*v, m));
        let target = voice
            .filter(|v| tl.voices[*v].part == p && has(v))
            .or_else(|| {
                voices
                    .iter()
                    .copied()
                    .filter(|v| tl.voices[*v].home == *staff && has(v))
                    .min_by_key(|v| tl.voices[*v].number)
            })
            .or_else(|| voices.iter().copied().find(has));
        if let DirKind::Tempo { .. } | DirKind::MetricRelation(..) = d.dir.kind {
            cx.object(p, m, "tempo", d.dir.src, json!({}));
        }
        timed.entry(m).or_default().push((
            target,
            Insert {
                at: *at,
                seq: d.seq,
                what: InsertKind::Dir(d.dir.clone(), *staff, *voice),
            },
        ));
    }
    // Chord symbols and figured bass go with the first voice of their staff.
    let symbols = tl
        .harmonies
        .iter()
        .filter(|h| tl.staves[h.staff].part == p)
        .map(|h| (h.at, h.seq, h.staff, InsertKind::Harmony(h.clone())))
        .chain(
            tl.figures
                .iter()
                .filter(|f| tl.staves[f.staff].part == p)
                .map(|f| (f.at, f.seq, f.staff, InsertKind::Figure(f.clone()))),
        );
    for (at, seq, staff, what) in symbols {
        let m = measures::find(ms, at);
        let has = |v: &VoiceId| by_measure.contains_key(&(*v, m));
        let target = voices
            .iter()
            .copied()
            .filter(|v| tl.voices[*v].home == staff && has(v))
            .min_by_key(|v| tl.voices[*v].number)
            .or_else(|| voices.iter().copied().find(has));
        timed
            .entry(m)
            .or_default()
            .push((target, Insert { at, seq, what }));
    }

    // An instrument change plays the new instrument's MIDI program from its moment.
    let route = playback::routes(tl)[p];
    let insts = part_instruments(part);
    let mut last_inst = 0;
    for c in &part.changes {
        let i = instrument_at(part, c.at);
        if i == last_inst || insts.len() < 2 || !drums_used(tl, p).is_empty() {
            continue;
        }
        last_inst = i;
        let mut mi = El::new("midi-instrument").attr("id", format!("P{}-I{}", p + 1, i + 1));
        if let Some(prog) = written_program(route, &insts[i]) {
            mi.push(El::text("midi-program", prog.to_string()));
        }
        let m = measures::find(ms, c.at);
        let has = |v: &VoiceId| by_measure.contains_key(&(*v, m));
        let target = voices.iter().copied().find(has);
        timed.entry(m).or_default().push((
            target,
            Insert {
                at: c.at,
                seq: 0,
                what: InsertKind::Raw(El::new("sound").child(mi)),
            },
        ));
    }

    // Current per-staff attribute state.
    let mut cur_key: Vec<Option<Key>> = vec![None; staves.len()];
    let mut cur_clef: Vec<Option<Clef>> = vec![None; staves.len()];
    // Written clefs are sorted by (beat, grace time, source order). Each
    // change belongs to exactly one measure, so consume each staff once.
    let mut next_clef = vec![0_usize; staves.len()];
    let mut after_header = vec![0_usize; staves.len()];
    let mut cur_transp: Vec<Option<Transp>> = vec![None; staves.len()];
    let compress_runs = multirest_runs(cx, &voices)?;
    let mut repeat_styles = percent_styles(tl, ms, p, multi)?;
    let mut fills: Vec<(Q, Q)> = Vec::with_capacity(ms.len());

    for (mi, m) in ms.iter().enumerate() {
        let mut mel = El::new("measure").attr("number", m.number.to_string());
        if m.implicit {
            mel.set_attr("implicit", "yes");
        }
        // LilyPond breaks lines only at bar lines; the break applies to every part.
        if mi > 0 {
            if let Some((_, page)) = tl.breaks.iter().find(|(t, _)| *t == m.start) {
                let attr = if *page { "new-page" } else { "new-system" };
                mel.push(El::new("print").attr(attr, "yes"));
            }
        }
        // Attributes at the measure start.
        let mut attrs = El::new("attributes");
        if mi == 0 {
            attrs.push(El::text("divisions", cx.divisions.to_string()));
        }
        let mut keys: Vec<Option<Key>> = vec![None; staves.len()];
        let mut prev_keys: Vec<Option<Key>> = vec![None; staves.len()];
        let mut key_srcs: Vec<Option<usize>> = vec![None; staves.len()];
        let mut mid: Vec<(Q, usize, El, StaffId)> = Vec::new();
        for (si, &s) in staves.iter().enumerate() {
            let staff = &tl.staves[s];
            let at_start = m.start;
            // Changes inside the measure become attributes in the voice stream.
            for (t, seq, k) in &staff.keys {
                if *t > m.start && *t < m.end {
                    let prev = staff
                        .keys
                        .iter()
                        .filter(|(t2, s2, _)| (*t2, *s2) < (*t, *seq))
                        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
                        .map(|(_, _, k2)| *k2);
                    mid.push((*t, *seq, key_el(k, prev, multi.then_some(staff.number)), s));
                    let src = tl.srcs.get(seq).copied();
                    cx.object(
                        p,
                        mi,
                        "key",
                        src,
                        json!({"fifths": k.fifths, "mode": k.mode}),
                    );
                }
            }
            let changes = &clefs[si];
            let next = &mut next_clef[si];
            while changes
                .get(*next)
                .is_some_and(|c| c.at < m.start || c.at == m.start && !c.follows_grace)
            {
                *next += 1;
            }
            after_header[si] = *next;
            while let Some(change) = changes.get(*next).filter(|c| c.at < m.end) {
                let ci = *next;
                *next += 1;
                let (t, seq, c) = (change.at, change.seq, change.clef);
                // LilyPond prints no clef that restates the one in force (two voices of
                // a staff setting the same clef, `\clef treble` on a treble staff).
                let before = ci
                    .checked_sub(1)
                    .map_or_else(|| default_clef(staff), |i| clefs[si][i].clef.clone());
                if before != *c {
                    let mut el = clef_el(c, multi.then_some(staff.number), staff.clef_hidden);
                    // At the opening beat, distinguish a clef after an initial
                    // grace from the measure header, even when the principal's
                    // voice is serialized before the graces of another voice.
                    if t == m.start {
                        el.set_attr("after-barline", "yes");
                    }
                    mid.push((t, seq, el, s));
                }
                let src = tl.srcs.get(&seq).copied();
                let extra = if multi {
                    json!({"staff": staff.number})
                } else {
                    json!({})
                };
                cx.object(p, mi, "clef", src, extra);
            }
            if let Some(k) = last_at(&staff.keys, at_start) {
                if cur_key[si] != Some(k) {
                    keys[si] = Some(k);
                    prev_keys[si] = cur_key[si];
                    cur_key[si] = Some(k);
                    key_srcs[si] =
                        last_seq(&staff.keys, at_start).and_then(|q| tl.srcs.get(&q).copied());
                }
            }
        }
        // A \time inside the measure applies to every staff of the part.
        for &(t, sig) in &m.mid_times {
            let event = tl
                .times
                .iter()
                .filter(|(t2, _, _)| *t2 == t)
                .max_by_key(|(_, q, _)| *q);
            let seq = event.map_or(0, |(_, q, _)| *q);
            let src = event.and_then(|(_, q, _)| {
                tl.time_srcs
                    .get(&(p, t))
                    .or_else(|| tl.srcs.get(q))
                    .copied()
            });
            mid.push((t, seq, time_el(sig), staves[0]));
            cx.object(p, mi, "time", src, json!({"time": [sig.num, sig.den]}));
        }
        // Keep cur_key in sync with mid-measure keys for the next measure.
        if keys.iter().any(Option::is_some) {
            let all_same = keys.iter().all(|k| k.is_some() && *k == keys[0]);
            if all_same || !multi {
                if let Some((si, k)) = keys.iter().enumerate().find_map(|(i, k)| k.map(|k| (i, k)))
                {
                    attrs.push(key_el(&k, prev_keys[si], None));
                    cx.object(
                        p,
                        mi,
                        "key",
                        key_srcs[si],
                        json!({"fifths": k.fifths, "mode": k.mode}),
                    );
                }
            } else {
                for (si, k) in keys.iter().enumerate() {
                    if let Some(k) = k {
                        attrs.push(key_el(k, prev_keys[si], Some(tl.staves[staves[si]].number)));
                        cx.object(
                            p,
                            mi,
                            "key",
                            key_srcs[si],
                            json!({"fifths": k.fifths, "mode": k.mode}),
                        );
                    }
                }
            }
        }
        if m.show_time {
            attrs.push(time_el(m.time));
            let event = tl
                .times
                .iter()
                .filter(|(t, _, _)| *t <= m.start)
                .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            let src = event.and_then(|(t, q, _)| {
                tl.time_srcs
                    .get(&(p, *t))
                    .or_else(|| tl.srcs.get(q))
                    .copied()
            });
            cx.object(
                p,
                mi,
                "time",
                src,
                json!({"time": [m.time.num, m.time.den]}),
            );
        }
        if mi == 0 && multi {
            attrs.push(El::text("staves", staves.len().to_string()));
        }
        for (si, &s) in staves.iter().enumerate() {
            let staff = &tl.staves[s];
            let header_clef = clefs[si][..after_header[si]].last();
            let c = header_clef
                .map(|c| c.clef.clone())
                .or_else(|| (mi == 0).then(|| default_clef(staff)));
            if let Some(c) = c {
                if cur_clef[si].as_ref() != Some(&c) {
                    attrs.push(clef_el(
                        &c,
                        multi.then_some(staff.number),
                        staff.clef_hidden,
                    ));
                    cur_clef[si] = Some(c);
                    let src = header_clef.and_then(|c| tl.srcs.get(&c.seq).copied());
                    let extra = if multi {
                        json!({"staff": staff.number})
                    } else {
                        json!({})
                    };
                    cx.object(p, mi, "clef", src, extra);
                }
            }
            if let Some(change) = clefs[si][after_header[si]..next_clef[si]].last() {
                cur_clef[si] = Some(change.clef.clone());
            }
        }
        if mi == 0 {
            for &s in staves {
                let staff = &tl.staves[s];
                if let Some(n) = staff.lines.filter(|n| *n != 5) {
                    let mut sd = El::new("staff-details");
                    if multi {
                        sd.set_attr("number", staff.number.to_string());
                    }
                    attrs.push(sd.child(El::text("staff-lines", n.to_string())));
                }
            }
        }
        for (si, &s) in staves.iter().enumerate() {
            let staff = &tl.staves[s];
            if let Some(t) = last_at(&staff.transpositions, m.start) {
                if cur_transp[si] != Some(t) {
                    let identity = t.diatonic == 0 && t.chromatic == 0 && t.octave == 0;
                    if !(identity && cur_transp[si].is_none()) {
                        attrs.push(transpose_el(&t, multi.then_some(staff.number)));
                    }
                    cur_transp[si] = Some(t);
                }
            }
        }
        if let Some((n, rested)) = compress_runs.get(&mi) {
            // A staff of the part that holds no rest there (spacers) keeps its empty bars.
            let all = staves.iter().all(|s| rested.contains(s));
            for &s in staves.iter().filter(|s| all || rested.contains(s)) {
                let mut style = El::new("measure-style");
                if !all {
                    style.set_attr("number", tl.staves[s].number.to_string());
                }
                attrs.push(style.child(El::text("multiple-rest", n.to_string())));
                if all {
                    break;
                }
            }
        }
        let styles = repeat_styles.remove(&mi).unwrap_or_default();
        let mut inner_styles = Vec::new();
        for (t, el2, s) in styles {
            if t == m.start {
                attrs.push(el2);
            } else {
                inner_styles.push((t, el2, s));
            }
        }
        if !attrs.children.is_empty() {
            mel.push(attrs);
        }
        // Mid-measure keys update the running state.
        for (t, _, el2, s) in &mid {
            if el2.name == "key" {
                let si = staves.iter().position(|x| x == s).unwrap_or(0);
                cur_key[si] = last_at(&tl.staves[*s].keys, *t);
            }
        }
        if let Some(left) = barline_left(tl, ms, mi) {
            mel.push(left);
        }
        // The tempo the MIDI starts with, so importers play at its speed (LilyPond's 60 per
        // quarter or the `\midi` block's tempo, not their own default).
        if let (0, 0, Some(qpm)) = (p, mi, cx.start_tempo) {
            mel.push(start_tempo_direction(qpm));
        }

        // Voice streams.
        let mut cursor = Q::ZERO;
        let mut inserts_by_voice: HashMap<Option<VoiceId>, Vec<Insert>> = HashMap::new();
        if let Some(list) = timed.remove(&mi) {
            for (v, ins) in list {
                inserts_by_voice.entry(v).or_default().push(ins);
            }
        }
        let inner = inner_styles.into_iter().map(|(t, el2, s)| (t, 0, el2, s));
        for (t, seq, el2, s) in mid.into_iter().chain(inner) {
            let written_voice = tl
                .staff_command_positions
                .get(&seq)
                .filter(|_| grace_lengths.contains_key(&(s, t)))
                .map(|&(v, _)| v)
                .filter(|v| by_measure.contains_key(&(*v, mi)));
            let target = written_voice
                .or_else(|| {
                    voices
                        .iter()
                        .copied()
                        .filter(|v| tl.voices[*v].home == s && by_measure.contains_key(&(*v, mi)))
                        .min_by_key(|v| tl.voices[*v].number)
                })
                .or_else(|| {
                    voices
                        .iter()
                        .copied()
                        .find(|v| by_measure.contains_key(&(*v, mi)))
                });
            inserts_by_voice.entry(target).or_default().push(Insert {
                at: t,
                seq,
                what: InsertKind::Attr(el2),
            });
        }
        // Directions that found no voice in this measure open the measure.
        if let Some(mut free) = inserts_by_voice.remove(&None) {
            free.sort_by(|a, b| a.at.cmp(&b.at).then(a.seq.cmp(&b.seq)));
            for ins in free {
                let rel = ins.at.sub(m.start)?;
                if rel > cursor {
                    mel.push(
                        El::new("forward")
                            .child(El::text("duration", cx.dur_text(rel.sub(cursor)?)?)),
                    );
                    cursor = rel;
                }
                if let Some(e) = insert_el(cx, ins, multi, Q::ZERO)? {
                    mel.push(e);
                }
            }
        }
        let mut reach = cursor;
        for &v in &voices {
            let list = by_measure.get(&(v, mi));
            let inserts = inserts_by_voice.remove(&Some(v)).unwrap_or_default();
            if list.is_none() && inserts.is_empty() {
                continue;
            }
            let empty = Vec::new();
            cursor = write_voice(
                cx,
                &mut mel,
                p,
                v,
                mi,
                list.unwrap_or(&empty),
                inserts,
                multi,
                cursor,
            )?;
            reach = reach.max(cursor);
        }
        fills.push((reach, cursor));
        if let Some(right) = barline_right(tl, ms, mi) {
            mel.push(right);
        }
        el.push(mel);
    }
    Ok((el, fills))
}

/// A part whose music runs out inside a measure that other parts fill (a short bar
/// variable: LilyPond warns, and prints nothing in the rest of that staff) still lasts as
/// long as the others there: a `<forward>` before the closing bar line. `fills` gives each
/// part's written reach and final position per measure. Measures with a time change inside
/// or longer than their time signature are left as they are, and so is a measure where the
/// part has nothing.
fn pad_short_measures(cx: &Ctx, parts: &mut [(El, Vec<(Q, Q)>)]) -> R<()> {
    for (mi, m) in cx.ms.iter().enumerate() {
        let longest = parts
            .iter()
            .filter_map(|(_, fills)| fills.get(mi).map(|f| f.0))
            .max()
            .unwrap_or(Q::ZERO);
        if !m.mid_times.is_empty() || longest > measures::sig_len(m.time)? {
            continue;
        }
        for (el, fills) in parts.iter_mut() {
            let Some(&(reach, cursor)) = fills.get(mi) else {
                continue;
            };
            let Some(measure) = el.children.get_mut(mi) else {
                continue;
            };
            if reach.is_zero() || reach >= longest {
                continue;
            }
            let at = measure
                .children
                .iter()
                .rposition(|c| c.name != "barline")
                .map_or(0, |i| i + 1);
            let forward =
                El::new("forward").child(El::text("duration", cx.dur_text(longest.sub(cursor)?)?));
            measure.children.insert(at, forward);
        }
    }
    Ok(())
}

/// The voices of a part in writing order, and the pieces each writes per measure. A voice that
/// only skips through a measure is not written there (an invisible voice layer adds nothing),
/// unless it is all the part has in that measure.
#[allow(clippy::type_complexity)]
fn written_pieces(
    tl: &Timeline,
    pieces: &[Vec<Piece>],
    p: PartId,
) -> (Vec<VoiceId>, HashMap<(VoiceId, usize), Vec<usize>>) {
    let voices: Vec<VoiceId> = {
        let mut v: Vec<VoiceId> = (0..tl.voices.len())
            .filter(|v| tl.voices[*v].part == p && !pieces[*v].is_empty())
            .collect();
        v.sort_by_key(|v| (tl.voices[*v].number, *v));
        v
    };
    let mut by_measure: HashMap<(VoiceId, usize), Vec<usize>> = HashMap::new();
    for &v in &voices {
        for (k, piece) in pieces[v].iter().enumerate() {
            by_measure.entry((v, piece.measure)).or_default().push(k);
        }
    }
    let skip_only = |v: VoiceId, list: &[usize]| {
        list.iter()
            .all(|k| matches!(tl.voices[v].events[pieces[v][*k].ev].kind, EvKind::Skip))
    };
    let mut silent: Vec<(VoiceId, usize)> = by_measure
        .iter()
        .filter(|((v, _), list)| skip_only(*v, list))
        .map(|(key, _)| *key)
        .collect();
    silent.sort_unstable();
    for (v, mi) in silent {
        let others = voices.iter().any(|o| {
            *o != v
                && by_measure
                    .get(&(*o, mi))
                    .is_some_and(|list| !skip_only(*o, list))
        });
        if others {
            by_measure.remove(&(v, mi));
        }
    }
    (voices, by_measure)
}

/// Measure styles to write per measure: (moment, `<measure-style>`, staff).
type Styles = HashMap<usize, Vec<(Q, El, StaffId)>>;

/// `\repeat percent` signs by measure. Passes of one or
/// two whole measures repeat as `<measure-repeat>`, shorter ones as `<beat-repeat>` slashes
/// (LilyPond's percent and slash signs); the music stays written out (MusicXML 4.0,
/// measure-repeat). Longer or unaligned patterns get no sign.
fn percent_styles(tl: &Timeline, ms: &[Measure], p: PartId, multi: bool) -> R<Styles> {
    let mut out: Styles = HashMap::new();
    let mut list: Vec<&Percent> = tl
        .percents
        .iter()
        .filter(|x| tl.staves[x.staff].part == p && x.count > 1 && !x.len.is_zero())
        .collect();
    list.sort_by(|a, b| a.start.cmp(&b.start).then(a.staff.cmp(&b.staff)));
    let Some(last) = ms.last() else {
        return Ok(out);
    };
    let is_bar = |t: Q| t == last.end || ms.iter().any(|m| m.start == t);
    for x in list {
        let number = multi.then(|| tl.staves[x.staff].number);
        let style = |child: El| {
            let mut e = El::new("measure-style");
            if let Some(n) = number {
                e.set_attr("number", n.to_string());
            }
            e.child(child)
        };
        let end = x.start.add(x.len.mul(Q::int(i64::from(x.count)))?)?;
        if end > last.end {
            continue;
        }
        let second = x.start.add(x.len)?;
        let first = measures::find(ms, x.start);
        // Measures per pass, when every pass is whole measures.
        let mut bars = None;
        if ms[first].start == x.start {
            let mut acc = Q::ZERO;
            let mut k = 0;
            while first + k < ms.len() && acc < x.len {
                acc = acc.add(ms[first + k].len()?)?;
                k += 1;
            }
            let mut aligned = acc == x.len;
            let mut t = x.start;
            for _ in 0..x.count {
                t = t.add(x.len)?;
                aligned &= is_bar(t);
            }
            if aligned && (k == 1 || k == 2) {
                bars = Some(k);
            }
        }
        let (start_el, stop_el) = if let Some(k) = bars {
            (
                El::text("measure-repeat", k.to_string()).attr("type", "start"),
                El::new("measure-repeat").attr("type", "stop"),
            )
        } else if x.len < ms[first].len()? {
            let mut e = El::new("beat-repeat").attr("type", "start");
            match x.beams {
                Some(b) if b > 1 => e.set_attr("slashes", b.to_string()),
                Some(_) => {}
                None => e.set_attr("use-dots", "yes"),
            }
            (e, El::new("beat-repeat").attr("type", "stop"))
        } else {
            continue;
        };
        out.entry(measures::find(ms, second))
            .or_default()
            .push((second, style(start_el), x.staff));
        // A measure repeat stops where the next measure starts, a beat repeat (and one that
        // runs to the last bar line) after its last note.
        let next = ms.iter().position(|m| m.start == end);
        let stop_at = match next {
            Some(i) if bars.is_some() => i,
            _ => measures::find_ending(ms, end),
        };
        out.entry(stop_at)
            .or_default()
            .push((end, style(stop_el), x.staff));
    }
    Ok(out)
}

/// Compressed multi-measure rests (`\compressEmptyMeasures`) by first measure: the number
/// of measures and the staves whose rest it is. As in LilyPond, a full-measure rest
/// compresses only over measures where every staff of the score rests (spacers count as
/// resting), and the compressed span ends where any staff's rest starts or ends (the
/// measures share their columns).
fn multirest_runs(cx: &Ctx, voices: &[VoiceId]) -> R<BTreeMap<usize, (usize, Vec<StaffId>)>> {
    let tl = cx.tl;
    let mut out = BTreeMap::new();
    if tl.compress.is_empty() {
        return Ok(out);
    }
    let compressed_at = |t: Q| {
        tl.compress
            .iter()
            .rev()
            .find(|(m, _)| *m <= t)
            .map(|(_, on)| *on)
            .unwrap_or(false)
    };
    // Measures some staff plays in, and measures where some staff's rest starts or where
    // the measure before ends one.
    let mut busy: HashSet<usize> = HashSet::new();
    let mut starts: HashSet<usize> = HashSet::new();
    for (v, ps) in cx.pieces.iter().enumerate() {
        if tl.voices[v].null {
            continue;
        }
        for pc in ps {
            match tl.voices[v].events[pc.ev].kind {
                EvKind::Skip => {}
                _ if pc.measure_rest => {
                    if pc.first {
                        starts.insert(pc.measure);
                    }
                    if pc.last {
                        starts.insert(pc.measure + 1);
                    }
                }
                _ => {
                    busy.insert(pc.measure);
                }
            }
        }
    }
    for &v in voices {
        let ps = &cx.pieces[v];
        let mut k = 0;
        while k < ps.len() {
            let origin = ps[k].ev;
            let mut j = k;
            while j < ps.len() && ps[j].ev == origin && ps[j].measure_rest {
                j += 1;
            }
            if j > k + 1 && compressed_at(ps[k].onset) {
                let staff = tl.voices[v].events[origin].staff;
                let mut put = |seg: Option<(usize, usize)>| {
                    if let Some((first, n)) = seg.filter(|(_, n)| *n > 1) {
                        let e = out.entry(first).or_insert((n, Vec::new()));
                        if !e.1.contains(&staff) {
                            e.1.push(staff);
                        }
                    }
                };
                // Split the rest into the spans every staff rests through together.
                let mut seg: Option<(usize, usize)> = None;
                for pc in &ps[k..j] {
                    let mi = pc.measure;
                    match seg {
                        Some((first, n)) if !busy.contains(&mi) && !starts.contains(&mi) => {
                            seg = Some((first, n + 1));
                        }
                        _ => {
                            put(seg);
                            seg = (!busy.contains(&mi)).then_some((mi, 1));
                        }
                    }
                }
                put(seg);
            }
            k = j.max(k + 1);
        }
    }
    Ok(out)
}

fn bar_style(value: &str) -> Option<&'static str> {
    Some(match value {
        "|." => "light-heavy",
        "||" => "light-light",
        ".|" => "heavy-light",
        "!" => "dashed",
        ";" => "dotted",
        "'" => "tick",
        "." => "heavy",
        ".." => "heavy-heavy",
        "|.|" => "light-heavy",
        "" => "none",
        _ => return None,
    })
}

/// Whether an ending of a printed repeat starts while another is open, in the order the music
/// is written.
fn nested_endings(tl: &Timeline) -> bool {
    let mut evs: Vec<&(Q, usize, RepeatEv)> = tl.repeats.iter().collect();
    evs.sort_by_key(|e| e.1);
    let mut open = 0usize;
    for (_, _, ev) in evs {
        match ev {
            RepeatEv::EndingStart(_) if open > 0 => return true,
            RepeatEv::EndingStart(_) => open += 1,
            RepeatEv::EndingStop(_) | RepeatEv::EndingDiscontinue(_) => {
                open = open.saturating_sub(1)
            }
            _ => {}
        }
    }
    false
}

fn barline_left(tl: &Timeline, ms: &[Measure], mi: usize) -> Option<El> {
    let mut forward = false;
    let mut ending: Option<String> = None;
    for (t, _, r) in &tl.repeats {
        let at = measures::find(ms, *t);
        if at != mi || *t == tl.end && !t.is_zero() && mi + 1 == ms.len() && *t == ms[mi].end {
            continue;
        }
        match r {
            RepeatEv::Forward => forward = true,
            RepeatEv::EndingStart(n) => ending = Some(n.clone()),
            _ => {}
        }
    }
    if !forward && ending.is_none() {
        return None;
    }
    let mut el = El::new("barline").attr("location", "left");
    if forward {
        el.push(El::text("bar-style", "heavy-light"));
    }
    if let Some(n) = ending {
        el.push(
            El::new("ending")
                .attr("number", n.clone())
                .attr("type", "start")
                .attr_text(n),
        );
    }
    if forward {
        el.push(El::new("repeat").attr("direction", "forward"));
    }
    Some(el)
}

fn barline_right(tl: &Timeline, ms: &[Measure], mi: usize) -> Option<El> {
    let mut backward: Option<Option<u32>> = None;
    let mut ending: Option<(String, &'static str)> = None;
    for (t, _, r) in &tl.repeats {
        let at = measures::find_ending(ms, *t);
        if at != mi {
            continue;
        }
        match r {
            RepeatEv::Backward(times) => backward = Some(*times),
            RepeatEv::EndingStop(n) => ending = Some((n.clone(), "stop")),
            RepeatEv::EndingDiscontinue(n) => ending = Some((n.clone(), "discontinue")),
            _ => {}
        }
    }
    let mut style = None;
    for (t, v) in &tl.barlines {
        if measures::find_ending(ms, *t) == mi {
            if let Some(s) = bar_style(v) {
                style = Some(s);
            }
        }
    }
    if backward.is_none() && ending.is_none() && style.is_none() {
        return None;
    }
    let mut el = El::new("barline").attr("location", "right");
    let style = if backward.is_some() {
        Some("light-heavy")
    } else {
        style
    };
    if let Some(s) = style {
        el.push(El::text("bar-style", s));
    }
    if let Some((n, ty)) = ending {
        // A bracket ending at a repeat bar line (an outer repeat's) gets its end hook.
        let ty = if backward.is_some() { "stop" } else { ty };
        el.push(El::new("ending").attr("number", n).attr("type", ty));
    }
    if let Some(times) = backward {
        let mut r = El::new("repeat").attr("direction", "backward");
        if let Some(t) = times {
            r.set_attr("times", t.to_string());
        }
        el.push(r);
    }
    Some(el)
}

trait AttrText {
    fn attr_text(self, text: String) -> El;
}

impl AttrText for El {
    fn attr_text(mut self, text: String) -> El {
        self.text = Some(text);
        self
    }
}

fn dir_el(cx: &mut Ctx, d: &DirEv, staff: Option<u32>, offset: Q, from: DirFrom) -> R<Option<El>> {
    // Score-level marks belong to no staff.
    let staff = match d.kind {
        DirKind::Tempo { .. }
        | DirKind::MetricRelation(..)
        | DirKind::Rehearsal { .. }
        | DirKind::MarkAuto(_)
        | DirKind::Segno
        | DirKind::Coda
        | DirKind::Signs { .. }
        | DirKind::Form { .. } => None,
        _ => staff,
    };
    let mut el = El::new("direction");
    if let Some(p) = d.placement {
        el.set_attr("placement", p);
    }
    let mut sound: Option<El> = None;
    let mut level: Option<El> = None;
    let dt = |child: El| El::new("direction-type").child(child);
    let words = |r: &TextRun| {
        let mut w = El::text("words", r.text.clone());
        if r.italic {
            w.set_attr("font-style", "italic");
        }
        if r.bold {
            w.set_attr("font-weight", "bold");
        }
        w
    };
    match &d.kind {
        DirKind::Dynamic(name) => {
            el.push(dt(El::new("dynamics").child(dynamic_el(name))));
            sound = sound_dynamics(name);
        }
        DirKind::Wedge { ty, niente, number } => {
            let mut w = El::new("wedge").attr("type", *ty);
            if *number > 1 {
                w.set_attr("number", number.to_string());
            }
            if *niente {
                w.set_attr("niente", "yes");
            }
            el.push(dt(w));
        }
        // TextSpanner text is italic in LilyPond's default style.
        DirKind::TextSpan {
            side: Side::Start,
            words: w,
        } => {
            let mut t = El::new("direction-type");
            for r in w {
                t.push(words(&TextRun {
                    italic: true,
                    ..r.clone()
                }));
            }
            if !t.children.is_empty() {
                el.push(t);
            }
            let n = cx.numbers.start(Span::Dashes(from.owner, true));
            el.push(dt(dashes_el("start", n)));
        }
        DirKind::TextSpan {
            side: Side::Stop, ..
        } => match cx.numbers.stop(Span::Dashes(from.owner, true)) {
            Some(n) => el.push(dt(dashes_el("stop", n))),
            None => return Ok(None),
        },
        DirKind::DynamicText { parts, editorial } => {
            for part in parts {
                el.push(match part {
                    DynPart::Dynamic(name) => dt(El::new("dynamics").child(dynamic_el(name))),
                    DynPart::Words(r) => dt(words(r)),
                });
            }
            if *editorial {
                level = Some(El::new("level").attr("bracket", "yes"));
            }
            // A dynamic inside a markup (`p dolce`) plays like the dynamic.
            sound = parts.iter().find_map(|part| match part {
                DynPart::Dynamic(name) => sound_dynamics(name),
                DynPart::Words(_) => None,
            });
        }
        DirKind::MetricRelation(left, right) => {
            let mut met = El::new("metronome");
            for n in left {
                met.push(metronome_note(n));
            }
            met.push(El::text("metronome-relation", "equals"));
            for n in right {
                met.push(metronome_note(n));
            }
            el.push(dt(met));
        }
        DirKind::Words(runs) => {
            if runs.is_empty() {
                return Ok(None);
            }
            let mut t = El::new("direction-type");
            for r in runs {
                t.push(words(r));
            }
            el.push(t);
        }
        DirKind::Dashes(side) => {
            let span = Span::Dashes(from.owner, false);
            match span_number(&mut cx.numbers, span, *side) {
                Some(n) => el.push(dt(dashes_el(mark_name(*side), n))),
                None => return Ok(None),
            }
        }
        DirKind::Pedal(m) => {
            // As LilyPond engraves the staff's pedals (`engrave_pedals`).
            let at = match (from.seq, from.at, from.owner) {
                (Some(seq), ..) => Some(PedalAt::Timed(seq)),
                (None, Some((e, i)), DirOwner::Voice(v)) => Some(PedalAt::Event(v, e, i)),
                _ => None,
            };
            let outs = match at.and_then(|k| cx.pedals.get(&k)) {
                Some(outs) => outs.clone(),
                None => vec![PedalOut {
                    action: m.action,
                    sign: true,
                    line: true,
                }],
            };
            for out in outs {
                let (types, snd) = pedal_els(m, out, staff);
                for t in types {
                    el.push(t);
                }
                if snd.is_some() {
                    sound = snd;
                }
            }
            // Nothing printed (a release with none down, the una corda pedal's empty change
            // string).
            if el.children.is_empty() {
                return Ok(None);
            }
        }
        DirKind::OctaveShift(..) => {
            // The brackets as LilyPond engraves them (`engrave_ottavas`); an `\ottava` that
            // changes nothing prints nothing.
            let plan = from.seq.and_then(|s| cx.ottavas.get(&s).copied());
            let Some(plan) = plan else {
                return Ok(None);
            };
            let shift = |ty: &str, number: u32, size: u32| {
                let mut e = El::new("octave-shift").attr("type", ty);
                if number > 1 {
                    e.set_attr("number", number.to_string());
                }
                dt(e.attr("size", size.to_string()))
            };
            if let Some((id, size)) = plan.stop {
                let n = cx.numbers.pair(Span::OctaveShift(id));
                el.push(shift("stop", n, size));
            }
            if let Some((id, ty, size)) = plan.start {
                let n = cx.numbers.pair(Span::OctaveShift(id));
                el.push(shift(ty, n, size));
            }
            if plan.stop.is_none() && plan.start.is_none() {
                return Ok(None);
            }
        }
        DirKind::Rehearsal { text, bold } => {
            let mut r = El::text("rehearsal", text.clone());
            if *bold {
                r.set_attr("font-weight", "bold");
            }
            el.push(dt(r));
        }
        DirKind::Segno => el.push(dt(El::new("segno"))),
        DirKind::MarkAuto(_) => return Ok(None),
        DirKind::Coda => el.push(dt(El::new("coda"))),
        DirKind::Signs { sign, count, .. } => {
            let name = match sign {
                FormSign::Segno => "segno",
                FormSign::Coda => "coda",
            };
            let mut t = El::new("direction-type");
            for _ in 0..(*count).max(1) {
                t.push(El::new(name));
            }
            el.push(t);
        }
        DirKind::Form {
            sign,
            words: w,
            sound: attrs,
            ..
        } => {
            match sign {
                Some(FormSign::Segno) => el.push(dt(El::new("segno"))),
                Some(FormSign::Coda) => el.push(dt(El::new("coda"))),
                None => {}
            }
            if !w.is_empty() {
                let mut t = El::new("direction-type");
                for r in w {
                    t.push(words(r));
                }
                el.push(t);
            }
            let mut snd = El::new("sound");
            for (name, value) in attrs {
                snd.set_attr(name, value.clone());
            }
            // A jump without a printed sign stands alone in the measure.
            if el.children.is_empty() {
                return Ok((!attrs.is_empty()).then_some(snd));
            }
            if !attrs.is_empty() {
                sound = Some(snd);
            }
        }
        DirKind::Tempo {
            words: w,
            unit,
            bpm,
        } => {
            if !w.is_empty() {
                let mut t = El::new("direction-type");
                for r in w {
                    t.push(words(r));
                }
                el.push(t);
            }
            if let (Some(u), Some((lo, hi))) = (unit, bpm) {
                let mut met = El::new("metronome");
                met.push(El::text("beat-unit", u.ty.name()));
                for _ in 0..u.dots {
                    met.push(El::new("beat-unit-dot"));
                }
                let per = match hi {
                    Some(h) => format!("{lo}-{h}"),
                    None => lo.to_string(),
                };
                met.push(El::text("per-minute", per));
                el.push(dt(met));
                // Quarter notes per minute, at the middle of a range, as the MIDI plays it
                // (`ariolos-midi` tempo.rs).
                let mut len = u.ty.length();
                let mut add = len;
                for _ in 0..u.dots {
                    add = add.mul(Q::new(1, 2)?)?;
                    len = len.add(add)?;
                }
                let mid = match hi {
                    Some(h) => Q::new(i128::from(*lo) + i128::from(*h), 2)?,
                    None => Q::int(*lo),
                };
                let q = mid.mul(len)?.mul(Q::int(4))?;
                sound = Some(El::new("sound").attr("tempo", decimal(q)));
            }
            if el.children.is_empty() {
                return Ok(None);
            }
        }
    }
    if !offset.is_zero() {
        el.push(El::text("offset", cx.dur_text_signed(offset)?));
    }
    if let Some(l) = level {
        el.push(l);
    }
    // The effect is staff-wide. The voice locates the change within the grace
    // notes at this beat, especially when two voices carry unequal grace groups.
    if let (DirKind::OctaveShift(..), DirOwner::Voice(v)) = (&d.kind, from.owner) {
        el.push(El::text("voice", cx.tl.voices[v].number.to_string()));
    }
    if let Some(s) = staff {
        el.push(El::text("staff", s.to_string()));
    }
    if let Some(s) = sound {
        el.push(s);
    }
    Ok(Some(el))
}

/// The starting tempo as every tempo is written, a direction (consumers that keep or move
/// tempo marks look there): a quarter-note metronome mark that does not print, and its
/// `<sound tempo>`.
fn start_tempo_direction(qpm: f64) -> El {
    let value = decimals(qpm);
    El::new("direction")
        .attr("placement", "above")
        .child(
            El::new("direction-type").child(
                El::new("metronome")
                    .attr("print-object", "no")
                    .child(El::text("beat-unit", "quarter"))
                    .child(El::text("per-minute", value.clone())),
            ),
        )
        .child(El::new("sound").attr("tempo", value))
}

/// `<sound dynamics>`: the velocity the MIDI plays a dynamic mark with, in percent of
/// velocity 90 (MusicXML's forte), to two decimals.
fn sound_dynamics(name: &str) -> Option<El> {
    let v = playback::mark_velocity(name)?;
    Some(El::new("sound").attr("dynamics", decimals(v / 90.0 * 100.0)))
}

fn dynamic_el(name: &str) -> El {
    match dynamic_element(name) {
        Some(n) => El::new(n),
        None => El::text("other-dynamics", name.to_string()),
    }
}

fn metronome_note(n: &MetNote) -> El {
    let mut e = El::new("metronome-note").child(El::text("metronome-type", n.written.ty.name()));
    for _ in 0..n.written.dots {
        e.push(El::new("metronome-dot"));
    }
    for (level, state) in &n.beams {
        e.push(El::text("metronome-beam", *state).attr("number", level.to_string()));
    }
    if let Some((side, actual, normal)) = n.tuplet {
        e.push(
            El::new("metronome-tuplet")
                .attr("type", mark_name(side))
                .attr("bracket", "yes")
                .child(El::text("actual-notes", actual.to_string()))
                .child(El::text("normal-notes", normal.to_string())),
        );
    }
    e
}

/// A pedal mark's `<direction-type>`s and `<sound>`, as `engrave_pedals` plans it (`out`): the
/// action, and whether its sign and its bracket line print. The damper pedal is `<pedal>` with
/// LilyPond's style: text ("Ped." .. "*"), a bracket line, or both (mixed: "Ped." at the
/// start). The sostenuto pedal starts with `type="sostenuto"` and is number 2, so it never
/// closes a damper pedal line, and sounds as `sostenuto-pedal`. A pedal without its line (a
/// bracket LilyPond drops) is written `line="no"` with its sign said. The una corda pedal has
/// no `<pedal>`: it prints its words, and its bracket lines as `<bracket>`s, hooked up at both
/// ends as LilyPond draws them; a change ends one bracket and starts the next.
fn pedal_els(m: &PedalMark, out: PedalOut, staff: Option<u32>) -> (Vec<El>, Option<El>) {
    let dt = |child: El| El::new("direction-type").child(child);
    let words = |w: &str| dt(El::text("words", w));
    let yes = |b: bool| if b { "yes" } else { "no" };
    // Una corda brackets of up to three staves of a part never share a number.
    let number = match staff {
        Some(s @ 1..=3) => 2 * s - 1,
        _ => 1,
    };
    let bracket = |ty: &str| {
        dt(El::new("bracket")
            .attr("type", ty)
            .attr("number", number.to_string())
            .attr("line-end", "up"))
    };
    let lines = |down: Option<&str>| {
        let mut v: Vec<El> = Vec::new();
        if out.action == PedalAction::Down {
            v.extend(down.map(words));
        }
        if out.line {
            match out.action {
                PedalAction::Down => v.push(bracket("start")),
                PedalAction::Up => v.push(bracket("stop")),
                PedalAction::Change => v.extend([bracket("stop"), bracket("start")]),
            }
        }
        v
    };
    let snd = |attr: &'static str| match out.action {
        PedalAction::Change => None,
        a => Some(El::new("sound").attr(attr, yes(a == PedalAction::Down))),
    };
    let mark = |down: &'static str| {
        let ty = match out.action {
            PedalAction::Down => down,
            PedalAction::Up => "stop",
            PedalAction::Change => "change",
        };
        let mut p = El::new("pedal").attr("type", ty);
        if m.pedal == Pedal::Sostenuto {
            p.set_attr("number", "2");
        }
        match m.style {
            PedalStyle::Text => {
                if !out.sign {
                    p.set_attr("sign", "no");
                }
            }
            _ if !out.line => {
                p.set_attr("line", "no");
                p.set_attr("sign", yes(out.sign && m.style == PedalStyle::Mixed));
            }
            PedalStyle::Bracket => {
                p.set_attr("line", "yes");
                p.set_attr("sign", "no");
            }
            PedalStyle::Mixed => {
                p.set_attr("line", "yes");
                if out.action == PedalAction::Down {
                    p.set_attr("sign", yes(out.sign));
                }
            }
        }
        dt(p)
    };
    match m.pedal {
        Pedal::Sustain => (vec![mark("start")], None),
        Pedal::UnaCorda => {
            let types = match (m.style, out.action) {
                // LilyPond's change string of the una corda pedal is empty.
                (PedalStyle::Text, PedalAction::Change) => Vec::new(),
                (PedalStyle::Text, _) if !out.sign => Vec::new(),
                (PedalStyle::Text, PedalAction::Down) => vec![words("una corda")],
                (PedalStyle::Text, PedalAction::Up) => vec![words("tre corde")],
                (PedalStyle::Bracket, _) => lines(None),
                (PedalStyle::Mixed, _) => lines(Some("una corda").filter(|_| out.sign)),
            };
            (types, snd("soft-pedal"))
        }
        Pedal::Sostenuto => (vec![mark("sostenuto")], snd("sostenuto-pedal")),
    }
}

fn decimal(q: Q) -> String {
    if q.den() == 1 {
        return q.num().to_string();
    }
    let whole = q.num().div_euclid(q.den());
    let frac = q.num().rem_euclid(q.den());
    let hundredths = (frac * 100 + q.den() / 2) / q.den();
    if hundredths >= 100 {
        return (whole + 1).to_string();
    }
    format!("{whole}.{hundredths:02}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

impl Ctx<'_> {
    fn dur_text_signed(&self, len: Q) -> R<String> {
        if len.is_neg() {
            Ok(format!("-{}", self.dur_text(Q::ZERO.sub(len)?)?))
        } else {
            self.dur_text(len)
        }
    }
}

fn insert_el(cx: &mut Ctx, ins: Insert, multi: bool, offset: Q) -> R<Option<El>> {
    match ins.what {
        InsertKind::Dir(d, staff, voice) => {
            let n = multi.then(|| cx.tl.staves[staff].number);
            let from = DirFrom {
                owner: voice.map_or(DirOwner::Staff(staff), DirOwner::Voice),
                seq: Some(ins.seq),
                at: None,
            };
            dir_el(cx, &d, n, offset, from)
        }
        InsertKind::Attr(el) => Ok(Some(El::new("attributes").child(el))),
        InsertKind::Raw(el) => Ok(Some(el)),
        InsertKind::Harmony(h) => {
            let staff = &cx.tl.staves[h.staff];
            let n = multi.then_some(staff.number);
            let offset = if offset.is_zero() {
                None
            } else {
                Some(cx.dur_text_signed(offset)?)
            };
            let harmony = written_harmony(&h.harmony, staff, h.at);
            // `chordChanges` still prints a repeated chord at the start of a line; only
            // explicit breaks are known lines.
            let mi = measures::find(cx.ms, h.at);
            let line_start =
                mi > 0 && cx.ms[mi].start == h.at && cx.tl.breaks.iter().any(|(t, _)| *t == h.at);
            Ok(Some(harmony.element(h.print || line_start, offset, n)))
        }
        InsertKind::Figure(f) => {
            let m = &cx.ms[measures::find(cx.ms, f.at)];
            let dur = f.dur.min(m.end.sub(f.at)?);
            let duration = (dur > Q::ZERO).then(|| cx.dur_text(dur)).transpose()?;
            Ok(Some(crate::figures::element(&f.figures, duration)))
        }
    }
}

/// A chord symbol in a transposing part is written like the part's notes: at written pitch
/// (concert pitch minus the `<transpose>` interval).
fn written_harmony(h: &crate::harmony::Harmony, staff: &Staff, at: Q) -> crate::harmony::Harmony {
    let Some(t) = last_at(&staff.transpositions, at) else {
        return h.clone();
    };
    let iv = Interval {
        steps: -(t.diatonic + 7 * t.octave),
        halves: -(t.chromatic + 12 * t.octave) * 2,
    };
    h.transposed(iv).unwrap_or_else(|| h.clone())
}

#[allow(clippy::too_many_arguments)]
fn write_voice(
    cx: &mut Ctx,
    mel: &mut El,
    p: PartId,
    v: VoiceId,
    mi: usize,
    list: &[usize],
    mut inserts: Vec<Insert>,
    multi: bool,
    start_cursor: Q,
) -> R<Q> {
    let tl = cx.tl;
    let m = &cx.ms[mi];
    let pieces = &cx.pieces[v];
    inserts.sort_by(|a, b| a.at.cmp(&b.at).then(a.seq.cmp(&b.seq)));
    // Attach each direction to the piece sounding at its moment (with an offset), or keep
    // it free when the voice is silent there.
    let mut attached: HashMap<usize, Vec<(Insert, Q)>> = HashMap::new();
    let mut free: Vec<Insert> = Vec::new();
    for ins in inserts {
        let is_attr = matches!(ins.what, InsertKind::Attr(_));
        // After-graces end the previous note; they never carry the next moment's marks.
        let after = |k: usize| {
            tl.voices[v].events[pieces[k].ev]
                .grace
                .is_some_and(|g| g.after)
        };
        let container = list.iter().rev().copied().find(|k| {
            let pc = &pieces[*k];
            !after(*k)
                && pc.onset <= ins.at
                && (ins.at < pc.onset.add(pc.dur).unwrap_or(pc.onset) || pc.onset == ins.at)
        });
        match container {
            Some(k) if !is_attr || pieces[k].onset == ins.at => {
                // When a written change follows a grace, preserve its place between
                // the printed heads even though their sounding onset is identical.
                let next = tl
                    .staff_command_positions
                    .get(&ins.seq)
                    .filter(|(voice, _)| *voice == v)
                    .map_or(0, |(_, next)| *next);
                let k = list
                    .iter()
                    .copied()
                    .find(|j| {
                        pieces[*j].onset == pieces[k].onset && pieces[*j].ev >= next && !after(*j)
                    })
                    .unwrap_or(k);
                let off = ins.at.sub(pieces[k].onset)?;
                attached.entry(k).or_default().push((ins, off));
            }
            _ => free.push(ins),
        }
    }
    // Back up only to where this voice starts, so a voice entering late needs no forward.
    let mut cursor = start_cursor;
    let first_piece = list
        .first()
        .map(|k| pieces[*k].onset.sub(m.start))
        .transpose()?;
    let first_free = free.first().map(|i| i.at.sub(m.start)).transpose()?;
    let first = match (first_piece, first_free) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    if let Some(f) = first {
        let f = f.max(Q::ZERO);
        if cursor > f {
            mel.push(El::new("backup").child(El::text("duration", cx.dur_text(cursor.sub(f)?)?)));
            cursor = f;
        }
    }
    // Bare spacers ending a voice written after another one in the measure are a
    // <forward>. A spacer carrying notation must remain an invisible note.
    let mut keep = list.len();
    if start_cursor > Q::ZERO {
        while keep > 0 {
            let k = list[keep - 1];
            let ev = &tl.voices[v].events[pieces[k].ev];
            let bare = matches!(ev.kind, EvKind::Skip)
                && !attached.contains_key(&k)
                && ev.dirs.is_empty()
                && ev.dirs_after.is_empty()
                && ev.marks.is_empty()
                && ev.lyrics.is_empty();
            if !bare {
                break;
            }
            keep -= 1;
        }
    }
    let mut free = free.into_iter().peekable();
    let mut ordinal: i64 = -1;
    for &k in &list[..keep] {
        let pc = &pieces[k];
        let rel = pc.onset.sub(m.start)?;
        while let Some(ins) = free.peek() {
            let at = ins.at.sub(m.start)?;
            if at > rel {
                break;
            }
            let ins = free.next().expect("peeked");
            if at > cursor {
                mel.push(
                    El::new("forward").child(El::text("duration", cx.dur_text(at.sub(cursor)?)?)),
                );
                cursor = at;
            }
            let off = at.sub(cursor)?;
            if let Some(e) = insert_el(cx, ins, multi, off)? {
                mel.push(e);
            }
        }
        if rel > cursor {
            mel.push(
                El::new("forward").child(El::text("duration", cx.dur_text(rel.sub(cursor)?)?)),
            );
            cursor = rel;
        }
        let mut later: Vec<(Insert, Q)> = Vec::new();
        if let Some(list) = attached.remove(&k) {
            let mut list = list;
            list.sort_by(|a, b| a.0.at.cmp(&b.0.at).then(a.0.seq.cmp(&b.0.seq)));
            // Figure groups under one note follow each other by their durations; a gap
            // (a group starting after the note) is an unprinted placeholder.
            let mut figures_at = pc.onset;
            for (ins, off) in list {
                if let InsertKind::Figure(f) = &ins.what {
                    if f.at > figures_at {
                        let gap = cx.dur_text(f.at.sub(figures_at)?)?;
                        mel.push(crate::figures::element(&[], Some(gap)));
                    }
                    figures_at = f.at.add(f.dur)?.max(f.at);
                    if let Some(e) = insert_el(cx, ins, multi, Q::ZERO)? {
                        mel.push(e);
                    }
                    continue;
                }
                // Directions later in the note follow the note's own (written below).
                if off > Q::ZERO && matches!(ins.what, InsertKind::Dir(..)) {
                    later.push((ins, off));
                    continue;
                }
                if let Some(e) = insert_el(cx, ins, multi, off)? {
                    mel.push(e);
                }
            }
        }
        let ev = &tl.voices[v].events[pc.ev];
        let from = DirFrom {
            owner: DirOwner::Voice(v),
            seq: None,
            at: None,
        };
        if pc.first {
            for (i, d) in ev.dirs.iter().enumerate() {
                let staff = multi.then(|| tl.staves[ev.staff].number);
                let from = DirFrom {
                    at: Some((pc.ev, i)),
                    ..from
                };
                if let Some(e) = dir_el(cx, d, staff, Q::ZERO, from)? {
                    mel.push(e);
                }
            }
        }
        for (ins, off) in later.drain(..) {
            if let Some(e) = insert_el(cx, ins, multi, off)? {
                mel.push(e);
            }
        }
        ordinal += 1;
        write_piece(cx, mel, p, v, mi, k, multi, ordinal)?;
        if pc.last {
            for d in &ev.dirs_after {
                let staff = multi.then(|| tl.staves[ev.staff].number);
                if let Some(e) = dir_el(cx, d, staff, Q::ZERO, from)? {
                    mel.push(e);
                }
            }
        }
        cursor = cursor.add(pc.dur)?;
    }
    if let Some(&k) = list[keep..].last() {
        let end = pieces[k].onset.add(pieces[k].dur)?.sub(m.start)?;
        if end > cursor {
            mel.push(
                El::new("forward").child(El::text("duration", cx.dur_text(end.sub(cursor)?)?)),
            );
            cursor = end;
        }
    }
    for ins in free {
        let at = ins.at.sub(m.start)?;
        if at > cursor {
            mel.push(El::new("forward").child(El::text("duration", cx.dur_text(at.sub(cursor)?)?)));
            cursor = at;
        }
        let off = at.sub(cursor)?;
        if let Some(e) = insert_el(cx, ins, multi, off)? {
            mel.push(e);
        }
    }
    Ok(cursor)
}

/// The arpeggio sign of chord member `member`: every member rolls (with the number of its
/// roll, see `compute_arpeggios`); a bracket marks only the lowest and highest note.
fn arpeggio_el(a: &Arpeggio, ev: &Event, member: usize, number: Option<u32>) -> Option<El> {
    let EvKind::Note(heads) = &ev.kind else {
        return None;
    };
    if a.style == ArpeggioStyle::Bracket {
        let height = |i: usize| heads[i].pitch.height();
        let lowest = (0..heads.len()).min_by_key(|i| height(*i))?;
        let highest = (0..heads.len()).max_by_key(|i| height(*i))?;
        let ty = if member == lowest {
            "bottom"
        } else if member == highest {
            "top"
        } else {
            return None;
        };
        return Some(El::new("non-arpeggiate").attr("type", ty));
    }
    let mut e = El::new("arpeggiate");
    if let (true, Some(n)) = (a.per_staff, number) {
        e.set_attr("number", n.to_string());
    }
    match a.style {
        ArpeggioStyle::Up => e.set_attr("direction", "up"),
        ArpeggioStyle::Down => e.set_attr("direction", "down"),
        _ => {}
    }
    Some(e)
}

fn mark_name(side: Side) -> &'static str {
    match side {
        Side::Start => "start",
        Side::Stop => "stop",
    }
}

/// `<dashes>` with its number (1 unless overlapping dashes need another).
fn dashes_el(ty: &str, number: u32) -> El {
    let mut e = El::new("dashes").attr("type", ty);
    if number > 1 {
        e.set_attr("number", number.to_string());
    }
    e
}

/// The order the marks of a note are written in: a note inside a chain of glissandi ends the
/// incoming one before it starts its own (the walker adds a glissando's stop after the note's
/// own marks), so the stop takes the incoming glissando's number. Trill lines are in order
/// already (`engrave_trills`).
fn written_marks(marks: &[Mark]) -> Vec<&Mark> {
    let mut out: Vec<&Mark> = marks.iter().collect();
    let stop = out.iter().position(|m| **m == Mark::Glissando(Side::Stop));
    let start = out.iter().position(|m| **m == Mark::Glissando(Side::Start));
    if let (Some(i), Some(j)) = (stop, start) {
        if j < i {
            let m = out.remove(i);
            out.insert(j, m);
        }
    }
    out
}

/// A written side controls the half tie's curve, independently of the stem.
fn half_tie_el(ty: &str, dir: Option<ariolos_score::model::Dir>) -> El {
    let el = El::new("tied").attr("type", ty);
    match dir {
        Some(ariolos_score::model::Dir::Up) => el.attr("orientation", "over"),
        Some(ariolos_score::model::Dir::Down) => el.attr("orientation", "under"),
        None => el,
    }
}

/// A `<fingering>`, one element also for a finger change (`4-5`): Verovio draws the MusicXML
/// `substitution` pair as two stacked fingers. `placement` only for a side written in the source.
fn fingering_el(text: &str, dir: Option<ariolos_score::model::Dir>) -> El {
    let el = El::text("fingering", text.to_string());
    match dir {
        Some(ariolos_score::model::Dir::Up) => el.attr("placement", "above"),
        Some(ariolos_score::model::Dir::Down) => el.attr("placement", "below"),
        None => el,
    }
}

/// The number of a span's start or stop; `None` for a stop with no open start, which is not
/// written.
fn span_number(numbers: &mut Numbers, span: Span, side: Side) -> Option<u32> {
    match side {
        Side::Start => Some(numbers.start(span)),
        Side::Stop => numbers.stop(span),
    }
}

/// The length of a written value with its dots.
fn written_length(w: Written) -> R<Q> {
    let mut len = w.ty.length();
    let mut add = len;
    for _ in 0..w.dots {
        add = add.mul(Q::new(1, 2)?)?;
        len = len.add(add)?;
    }
    Ok(len)
}

#[allow(clippy::too_many_arguments)]
fn write_piece(
    cx: &mut Ctx,
    mel: &mut El,
    p: PartId,
    v: VoiceId,
    mi: usize,
    k: usize,
    multi: bool,
    ordinal: i64,
) -> R<()> {
    let tl = cx.tl;
    let pc = &cx.pieces[v][k];
    let ev = &tl.voices[v].events[pc.ev];
    let voice_no = tl.voices[v].number;
    let measure_no = cx.ms[mi].number;
    let staff_no = tl.staves[ev.staff].number;
    let dur_text = if ev.grace.is_none() {
        Some(cx.dur_text(pc.dur)?)
    } else {
        None
    };
    let printed = cx.accidentals.get(&(v, k)).cloned().unwrap_or_default();
    let beams = cx.beams.get(&(v, k)).cloned().unwrap_or_default();
    // time-modification: the product of all enclosing tuplets.
    let (mut actual, mut normal) = (1u64, 1u64);
    for t in &ev.tuplets {
        actual = actual.saturating_mul(u64::from(t.actual));
        normal = normal.saturating_mul(u64::from(t.normal));
    }
    let mut written = pc.written.filter(|_| !pc.measure_rest);
    if let (Some(w), None) = (written, ev.grace) {
        let expected = written_length(w)?.mul(Q::new(i128::from(normal), i128::from(actual))?)?;
        if expected != pc.dur && !pc.dur.is_zero() {
            match written_for(pc.dur) {
                // A spacer prints nothing: its value is its real length.
                Some(real) if matches!(ev.kind, EvKind::Skip) && actual == normal => {
                    written = Some(real)
                }
                // A duration multiplier (`c8.*5/6`) prints the written value, which lasts
                // the multiplier's share of it, as in a tuplet without a bracket.
                _ => {
                    let share = pc.dur.div(expected)?;
                    let (Ok(num), Ok(den)) =
                        (u64::try_from(share.num()), u64::try_from(share.den()))
                    else {
                        return Err(ExportError::limit("a duration multiplier is out of range"));
                    };
                    actual = actual.saturating_mul(den);
                    normal = normal.saturating_mul(num);
                }
            }
        }
    }
    // Tuplet brackets in level order, numbered in document order (`Numbers`).
    let mut tuplet_marks: Vec<El> = Vec::new();
    for t in ev.tuplets.iter().filter(|t| t.id != 0) {
        let Some(&(first, last)) = cx.tuplet_ends.get(&t.id) else {
            continue;
        };
        if first == (v, k) {
            let n = cx.numbers.start(Span::Tuplet(t.id));
            // With `bracket-visibility` unset LilyPond 2.26 prints only the number when the
            // bracket spans no time, or when one beam runs exactly from its first note to
            // its last.
            let line = first != last && cx.beam_ends.get(&first) != Some(&last);
            tuplet_marks.push(
                El::new("tuplet")
                    .attr("type", "start")
                    .attr("number", n.to_string())
                    .attr("bracket", if line { "yes" } else { "no" }),
            );
        }
        if last == (v, k) {
            if let Some(n) = cx.numbers.stop(Span::Tuplet(t.id)) {
                tuplet_marks.push(
                    El::new("tuplet")
                        .attr("type", "stop")
                        .attr("number", n.to_string()),
                );
            }
        }
    }

    // Heads to write (None for a rest), and for rests (display position, invisible).
    type RestInfo = Option<(Option<SPitch>, bool)>;
    let (heads, rest): (Vec<Option<&Head>>, RestInfo) = match &ev.kind {
        EvKind::Note(h) => (h.iter().map(Some).collect(), None),
        EvKind::Rest { pos, .. } => (vec![None], Some((*pos, false))),
        EvKind::Skip => (vec![None], Some((None, true))),
    };
    for (member, head) in heads.iter().enumerate() {
        let mut note = El::new("note");
        if let Some((_, true)) = rest {
            note.set_attr("print-object", "no");
        }
        if let Some(g) = &ev.grace {
            let mut ge = El::new("grace");
            if g.slash {
                ge.set_attr("slash", "yes");
            }
            if let Some(s) = g.steal_previous {
                ge.set_attr("steal-time-previous", s.to_string());
            }
            note.push(ge);
        }
        if member > 0 {
            note.push(El::new("chord"));
        }
        let tie_stop = pc.tie_in || head.is_some_and(|h| h.tie_stop && pc.first);
        let tie_start = pc.tie_out || head.is_some_and(|h| h.tie_start && pc.last);
        let repeat_tie = head.is_some_and(|h| h.repeat_tie && pc.first);
        match head {
            Some(h) if h.drum.is_some() => {
                // Drum positions count from the middle line, B4 on five lines; MusicXML
                // counts from the bottom line, E4 (percussion clef read as treble).
                let lines = tl.staves[ev.staff].lines.unwrap_or(5);
                let d = h.pitch.diatonic() + i32::try_from(lines).unwrap_or(5) - 5;
                let shown = SPitch {
                    step: d.rem_euclid(7) as u8,
                    alter: 0,
                    octave: d.div_euclid(7) as i8,
                };
                note.push(
                    El::new("unpitched")
                        .child(El::text("display-step", shown.letter()))
                        .child(El::text("display-octave", shown.octave.to_string())),
                );
            }
            Some(h) => {
                let mut pe = El::new("pitch");
                pe.push(El::text("step", h.pitch.letter()));
                if h.pitch.alter != 0 {
                    pe.push(El::text("alter", alter_text(h.pitch.alter)));
                }
                pe.push(El::text("octave", h.pitch.octave.to_string()));
                note.push(pe);
            }
            None => {
                let mut re = El::new("rest");
                if pc.measure_rest {
                    re.set_attr("measure", "yes");
                }
                if let Some((Some(pos), _)) = rest {
                    re.push(El::text("display-step", pos.letter()));
                    re.push(El::text("display-octave", pos.octave.to_string()));
                }
                note.push(re);
            }
        }
        if let Some(d) = &dur_text {
            note.push(El::text("duration", d.clone()));
        }
        if tie_stop || repeat_tie {
            note.push(El::new("tie").attr("type", "stop"));
        }
        if tie_start {
            note.push(El::new("tie").attr("type", "start"));
        }
        if let Some((_, Some(key), _)) = head.and_then(|h| h.drum) {
            note.push(El::new("instrument").attr("id", format!("P{}-I{}", p + 1, key)));
        } else if head.is_some_and(|h| h.drum.is_none()) && !tl.parts[p].changes.is_empty() {
            // A part with several score instruments names the one playing each note.
            let part = &tl.parts[p];
            if part_instruments(part).len() > 1 {
                let i = instrument_at(part, ev.onset);
                note.push(El::new("instrument").attr("id", format!("P{}-I{}", p + 1, i + 1)));
            }
        }
        note.push(El::text("voice", voice_no.to_string()));
        if let Some(w) = written {
            note.push(El::text("type", w.ty.name()));
            for _ in 0..w.dots {
                note.push(El::new("dot"));
            }
        }
        if let Some(h) = head.filter(|h| !h.hide_accidental) {
            if let Some(sign) = printed.get(member).copied().flatten() {
                let mut a = El::text("accidental", sign);
                if h.accidental == Some(AccMark::Cautionary) {
                    // LilyPond prints a cautionary accidental in parentheses.
                    a.set_attr("cautionary", "yes");
                    a.set_attr("parentheses", "yes");
                }
                note.push(a);
            }
        }
        if actual != normal {
            note.push(
                El::new("time-modification")
                    .child(El::text("actual-notes", actual.to_string()))
                    .child(El::text("normal-notes", normal.to_string())),
            );
        }
        if let (Some(dir), true) = (ev.stem, head.is_some()) {
            note.push(El::text(
                "stem",
                match dir {
                    ariolos_score::model::Dir::Up => "up",
                    ariolos_score::model::Dir::Down => "down",
                },
            ));
        }
        if let Some(h) = head {
            let shape = match h.drum {
                Some((_, _, n)) => Some(Notehead::shape(n)).filter(|n| n.shape != "normal"),
                None => h.harmonic.then_some(Notehead::HARMONIC).or(h.notehead),
            };
            // Written only where the fill differs from the duration's (black below a half).
            let black = written.is_some_and(|w| match w.ty {
                NoteType::Frac(n) => n >= 4,
                _ => false,
            });
            let filled = shape.and_then(|s| s.filled).filter(|f| *f != black);
            if h.parenthesized || shape.is_some() {
                let mut n = El::text("notehead", shape.map_or("normal", |s| s.shape));
                if let Some(f) = filled {
                    n.set_attr("filled", if f { "yes" } else { "no" });
                }
                if h.parenthesized {
                    n.set_attr("parentheses", "yes");
                }
                note.push(n);
            }
        }
        if multi {
            note.push(El::text("staff", staff_no.to_string()));
        }
        if member == 0 {
            for (level, state) in &beams {
                note.push(El::text("beam", *state).attr("number", level.to_string()));
            }
        }
        // Notations.
        let mut nots: Vec<El> = Vec::new();
        if tie_stop {
            nots.push(El::new("tied").attr("type", "stop"));
        }
        if tie_start {
            nots.push(El::new("tied").attr("type", "start"));
        }
        if repeat_tie {
            // The full tie and written incoming half tie are independent. MusicXML puts
            // a half tie's start and stop on the same note; its number distinguishes it
            // from the full tie. There is still only one sounding stop above.
            for ty in ["start", "stop"] {
                nots.push(half_tie_el(ty, head.and_then(|h| h.repeat_tie_dir)).attr("number", "2"));
            }
        }
        // A written let-ring half tie remains visible beside a real outgoing tie too.
        if let Some(h) =
            head.filter(|h| pc.last && (h.let_ring || ev.marks.contains(&Mark::LetRing)))
        {
            nots.push(half_tie_el("let-ring", h.let_ring_dir));
        }
        let first_member = member == 0;
        let mut ornaments: Vec<El> = Vec::new();
        let mut technical: Vec<El> = Vec::new();
        let mut articulations: Vec<El> = Vec::new();
        let mut ornament_accidentals: Vec<El> = Vec::new();
        if first_member {
            nots.extend(tuplet_marks.iter().cloned());
        }
        // A member's own fingerings first: a whole chord's (in `ev.marks`, on its first
        // member) stand beyond them, as the engraver stacks them.
        if let Some(h) = head.filter(|_| pc.first) {
            for (f, d) in &h.fingerings {
                technical.push(fingering_el(f, *d));
            }
        }
        for mk in written_marks(&ev.marks) {
            let applies = match mk {
                Mark::Arpeggiate(_) => head.is_some() && pc.first,
                // Glissandi leave the final tied piece for the next pitch.
                Mark::Glissando(Side::Start) => first_member && pc.last,
                _ => first_member && pc.first,
            };
            if !applies {
                continue;
            }
            match mk {
                Mark::Articulation(n) => articulations.push(El::new(n)),
                // `\espressivo` is the swell sign, MusicXML's soft accent.
                Mark::OtherArticulation(n) if n == "espressivo" => {
                    articulations.push(El::new("soft-accent"))
                }
                Mark::OtherArticulation(n) => {
                    articulations.push(El::text("other-articulation", n.clone()))
                }
                Mark::Breath => articulations.push(El::new("breath-mark")),
                Mark::Caesura => articulations.push(El::new("caesura")),
                Mark::Ornament(n) => {
                    let span =
                        *n == "trill-mark" && ev.marks.contains(&Mark::TrillSpan(Side::Start));
                    // The span owns its sign, including an explicit neighbouring \trill.
                    if !span || !ornaments.iter().any(|o| o.name == "trill-mark") {
                        let mut ornament = El::new(n);
                        if span {
                            match ev.trill_dir {
                                Some(ariolos_score::model::Dir::Up) => {
                                    ornament.set_attr("placement", "above")
                                }
                                Some(ariolos_score::model::Dir::Down) => {
                                    ornament.set_attr("placement", "below")
                                }
                                _ => {}
                            }
                        }
                        ornaments.push(ornament);
                    }
                }
                Mark::Mordent {
                    inverted,
                    long,
                    approach,
                    departure,
                } => {
                    let mut m = El::new(if *inverted {
                        "inverted-mordent"
                    } else {
                        "mordent"
                    });
                    if *long {
                        m.set_attr("long", "yes");
                    }
                    if let Some(a) = approach {
                        m.set_attr("approach", *a);
                    }
                    if let Some(d) = departure {
                        m.set_attr("departure", *d);
                    }
                    ornaments.push(m);
                }
                // The auxiliary's accidental where the key does not give it.
                Mark::TrillPitch(aux) => {
                    let key = last_at(&tl.staves[ev.staff].keys, ev.onset).map_or(0, |k| k.fifths);
                    if aux.alter != crate::notation::key_alters(key)[usize::from(aux.step)] {
                        ornament_accidentals.push(El::text(
                            "accidental-mark",
                            crate::notation::accidental_name(aux.alter, false),
                        ));
                    }
                }
                // Written with the ties above, on every head.
                Mark::LetRing => {}
                Mark::TrillSpan(side) => {
                    if let Some(n) = span_number(&mut cx.numbers, Span::Trill(v), *side) {
                        let mut line = El::new("wavy-line")
                            .attr("type", mark_name(*side))
                            .attr("number", n.to_string());
                        if *side == Side::Start {
                            match ev.trill_dir {
                                Some(ariolos_score::model::Dir::Up) => {
                                    line.set_attr("placement", "above")
                                }
                                Some(ariolos_score::model::Dir::Down) => {
                                    line.set_attr("placement", "below")
                                }
                                _ => {}
                            }
                        }
                        ornaments.push(line);
                    }
                }
                Mark::Tremolo(kind, n) => ornaments.push(El::text("tremolo", n.to_string()).attr(
                    "type",
                    match kind {
                        TremoloKind::Single => "single",
                        TremoloKind::Start => "start",
                        TremoloKind::Stop => "stop",
                    },
                )),
                Mark::Technical(n) => technical.push(El::new(n)),
                Mark::Fingering(f, d) => technical.push(fingering_el(f, *d)),
                Mark::StringNumber(s) => technical.push(El::text("string", s.to_string())),
                Mark::Fermata(d, shape) => {
                    let mut f = if shape.is_empty() {
                        El::new("fermata")
                    } else {
                        El::text("fermata", *shape)
                    };
                    if *d == Some(ariolos_score::model::Dir::Down) {
                        f.set_attr("type", "inverted");
                    } else {
                        f.set_attr("type", "upright");
                    }
                    nots.push(f);
                }
                Mark::Arpeggiate(a) => {
                    let number = cx.arpeggios.get(&(v, k)).copied();
                    if let Some(e) = arpeggio_el(a, ev, member, number) {
                        nots.push(e);
                    }
                }
                // LilyPond's glissando is a straight line; MusicXML's defaults to wavy.
                Mark::Glissando(side) => {
                    if let Some(n) = span_number(&mut cx.numbers, Span::Glissando(v), *side) {
                        nots.push(
                            El::new("glissando")
                                .attr("type", mark_name(*side))
                                .attr("number", n.to_string())
                                .attr("line-type", "solid"),
                        );
                    }
                }
                Mark::Slur(side, n) => {
                    if let Some(n) = span_number(&mut cx.numbers, Span::Slur(v, *n), *side) {
                        nots.push(
                            El::new("slur")
                                .attr("type", mark_name(*side))
                                .attr("number", n.to_string()),
                        );
                    }
                }
            }
        }
        if let Some(h) = head.filter(|_| pc.first) {
            if h.harmonic {
                technical.push(El::new("harmonic"));
            }
        }
        ornaments.extend(ornament_accidentals);
        if !ornaments.is_empty() {
            let mut o = El::new("ornaments");
            for x in ornaments {
                o.push(x);
            }
            nots.push(o);
        }
        if !technical.is_empty() {
            let mut t = El::new("technical");
            for x in technical {
                t.push(x);
            }
            nots.push(t);
        }
        if !articulations.is_empty() {
            let mut a = El::new("articulations");
            for x in articulations {
                a.push(x);
            }
            nots.push(a);
        }
        if !nots.is_empty() {
            let mut n = El::new("notations");
            for x in nots {
                n.push(x);
            }
            note.push(n);
        }
        if first_member && pc.first {
            for l in &ev.lyrics {
                // `number` identifies the line, not a printed stanza label. An
                // explicit empty name preserves an unlabeled line on import,
                // where external lyrics without a name use their number as label.
                let mut le = El::new("lyric")
                    .attr("number", l.verse.to_string())
                    .attr("name", l.name.clone().unwrap_or_default());
                if l.above {
                    le.set_attr("placement", "above");
                }
                for (i, runs) in l.text.iter().enumerate() {
                    if i > 0 {
                        le.push(El::text("elision", "\u{203f}"));
                    }
                    // A hyphen before the note belongs to its first elided part; a
                    // hyphen after it belongs to the last. Styled runs stay together.
                    let before = i == 0 && matches!(l.syllabic, "end" | "middle");
                    let after = i + 1 == l.text.len() && matches!(l.syllabic, "begin" | "middle");
                    let syllabic = match (before, after) {
                        (false, false) => "single",
                        (false, true) => "begin",
                        (true, false) => "end",
                        (true, true) => "middle",
                    };
                    le.push(El::text("syllabic", syllabic));
                    for run in runs {
                        let mut t = El::text("text", run.text.clone());
                        if run.italic {
                            t.set_attr("font-style", "italic");
                        }
                        if run.bold {
                            t.set_attr("font-weight", "bold");
                        }
                        le.push(t);
                    }
                }
                if l.extend {
                    le.push(El::new("extend"));
                }
                note.push(le);
            }
        }
        mel.push(note);
        // Source map.
        let kind = match (&ev.kind, pc.measure_rest) {
            (EvKind::Note(_), _) => "note",
            (EvKind::Skip, _) => "skip",
            (EvKind::Rest { measure: true, .. }, _) => "mrest",
            (EvKind::Rest { .. }, _) => "rest",
        };
        let mut entry = Map::new();
        entry.insert("part".into(), json!(p));
        entry.insert("staff".into(), json!(staff_no));
        entry.insert("measure".into(), json!(measure_no));
        entry.insert("voice".into(), json!(voice_no));
        entry.insert("idx".into(), json!(ordinal));
        entry.insert("member".into(), json!(member));
        entry.insert("kind".into(), json!(kind));
        if !ev.notated.is_zero() || ev.grace.is_some() {
            entry.insert(
                "dur".into(),
                json!([ev.notated.num() as i64, ev.notated.den() as i64]),
            );
        }
        let src = match head {
            Some(h) => h.src,
            None => ev.src,
        };
        if pc.first || !matches!(ev.kind, EvKind::Rest { measure: true, .. }) {
            if let (Some(off), Some(spans)) = (src, cx.spans) {
                if let Some((s, e)) = spans.token_span(off) {
                    entry.insert("span".into(), json!([s, e]));
                }
                if member == 0 && pc.first {
                    if let Some((s, e)) =
                        spans.dur_span(off, matches!(&ev.kind, EvKind::Note(h) if h.len() > 1))
                    {
                        entry.insert("dur_span".into(), json!([s, e]));
                    }
                }
            }
        }
        if pc.first {
            if let Some(spans) = cx.spans {
                let mut att: Vec<Value> = Vec::new();
                match (&ev.kind, head) {
                    (EvKind::Note(hs), Some(h)) if hs.len() > 1 => {
                        if let Some(o) = h.src {
                            att.extend(spans.attach(o, crate::srcmap::AttachAt::Member));
                        }
                        if member == 0 {
                            if let Some(o) = hs[0].src {
                                att.extend(spans.attach(o, crate::srcmap::AttachAt::Chord));
                            }
                        }
                    }
                    _ => {
                        if let Some(o) = src {
                            att = spans.attach(o, crate::srcmap::AttachAt::Event);
                        }
                    }
                }
                // Directions removed by tag filters are not attached.
                let has = |f: &dyn Fn(&DirKind) -> bool| {
                    ev.dirs
                        .iter()
                        .chain(ev.dirs_after.iter())
                        .any(|d| f(&d.kind))
                };
                att.retain(|a| match a.get(0).and_then(Value::as_str) {
                    Some("dyn") => has(&|k| matches!(k, DirKind::Dynamic(_))),
                    Some("wedge") => has(&|k| {
                        matches!(
                            k,
                            DirKind::Wedge { .. } | DirKind::Dashes(_) | DirKind::Words(_)
                        )
                    }),
                    Some("pedal") => has(&|k| matches!(k, DirKind::Pedal(_))),
                    _ => true,
                });
                // Directions of a dissolved spacer line belong to the note at their moment.
                if member == 0 {
                    for (at, off) in cx.moved.get(&v).map(Vec::as_slice).unwrap_or(&[]) {
                        let inside =
                            ev.onset <= *at && (*at < ev.onset.add(ev.dur)? || *at == ev.onset);
                        if inside && ev.grace.is_none() {
                            for a in spans.attach(*off, crate::srcmap::AttachAt::Event) {
                                let kind = a.get(0).and_then(Value::as_str).unwrap_or("");
                                if matches!(kind, "dyn" | "wedge" | "pedal") {
                                    att.push(a);
                                }
                            }
                        }
                    }
                }
                if !att.is_empty() {
                    entry.insert("attach".into(), Value::Array(att));
                }
            }
        }
        if let Some(h) = head.filter(|h| h.drum.is_none()) {
            entry.insert(
                "pitch".into(),
                json!({"step": h.pitch.letter(), "alter": alter_json(h.pitch.alter), "octave": h.pitch.octave}),
            );
            if h.transposed {
                entry.insert("transposed".into(), json!(true));
            }
        }
        if ev.grace.is_some() {
            entry.insert("grace".into(), json!(true));
        }
        cx.events.push(Value::Object(entry));
    }
    Ok(())
}

fn alter_text(alter: i8) -> String {
    if alter % 2 == 0 {
        (alter / 2).to_string()
    } else {
        format!("{}", f64::from(alter) / 2.0)
    }
}

fn alter_json(alter: i8) -> Value {
    if alter % 2 == 0 {
        json!(alter / 2)
    } else {
        json!(f64::from(alter) / 2.0)
    }
}

/// Numbers of rolls drawn separately at one moment of a part. LilyPond rolls each voice on
/// its own unless `connectArpeggios` joins them (then the roll has no number). A staff's
/// first voice keeps the staff number (none on a single staff rolling alone); a further
/// voice takes the lowest number free at that moment, up to 6 (MusicXML 3.0 number-level).
fn compute_arpeggios(cx: &mut Ctx) {
    const MAX: u32 = 6;
    let tl = cx.tl;
    // (part, onset, grace) -> (staff number, voice number, voice, piece)
    type Rolls = Vec<(u32, u32, VoiceId, usize)>;
    let mut groups: HashMap<(PartId, Q, bool), Rolls> = HashMap::new();
    for (vi, voice) in tl.voices.iter().enumerate() {
        for (pk, pc) in cx.pieces[vi].iter().enumerate() {
            let ev = &voice.events[pc.ev];
            let rolls = ev.marks.iter().any(|m| {
                matches!(m, Mark::Arpeggiate(a) if a.per_staff && a.style != ArpeggioStyle::Bracket)
            });
            if !pc.first || !rolls || !matches!(ev.kind, EvKind::Note(_)) {
                continue;
            }
            groups
                .entry((voice.part, pc.onset, ev.grace.is_some()))
                .or_default()
                .push((tl.staves[ev.staff].number, voice.number, vi, pk));
        }
    }
    for ((p, _, _), mut list) in groups {
        let multi = tl.parts[p].staves.len() > 1;
        if !multi && list.len() < 2 {
            continue;
        }
        list.sort_unstable();
        let mut used: HashSet<u32> = HashSet::new();
        let mut later = Vec::new();
        let mut last_staff = None;
        for (staff, _, vi, pk) in list {
            if last_staff == Some(staff) {
                later.push((staff, vi, pk));
                continue;
            }
            last_staff = Some(staff);
            let n = if multi { staff.min(MAX) } else { 1 };
            used.insert(n);
            cx.arpeggios.insert((vi, pk), n);
        }
        for (staff, vi, pk) in later {
            // Past six rolls at once the voice shares its staff's roll.
            let shared = if multi { staff.min(MAX) } else { 1 };
            let n = (1..=MAX).find(|n| !used.contains(n)).unwrap_or(shared);
            used.insert(n);
            cx.arpeggios.insert((vi, pk), n);
        }
    }
}

/// LilyPond's `extraNatural` for a staff at a moment: the staff's own setting, else the
/// score's, else on.
fn extra_natural(tl: &Timeline, staff: StaffId, t: Q) -> bool {
    let latest = |scope: Option<StaffId>| {
        let mut found: Option<(Q, Option<bool>)> = None;
        for &(at, s, on) in &tl.extra_natural {
            if at <= t && s == scope && found.is_none_or(|(f, _)| at >= f) {
                found = Some((at, on));
            }
        }
        found.and_then(|(_, on)| on)
    };
    latest(Some(staff)).or_else(|| latest(None)).unwrap_or(true)
}

/// Printed accidentals of every head (LilyPond's default style): per part and measure, in
/// sounding order, against the key and the alterations earlier in the measure.
fn compute_accidentals(cx: &mut Ctx) -> R<()> {
    let tl = cx.tl;
    // (part, measure) -> (onset, grace-first order, voice, piece)
    type Group = Vec<(Q, u8, VoiceId, usize)>;
    let mut groups: HashMap<(PartId, usize), Group> = HashMap::new();
    for (vi, voice) in tl.voices.iter().enumerate() {
        for (pk, pc) in cx.pieces[vi].iter().enumerate() {
            let ev = &voice.events[pc.ev];
            let order = match ev.grace {
                Some(g) if !g.after => 0,
                _ => 1,
            };
            groups
                .entry((voice.part, pc.measure))
                .or_default()
                .push((pc.onset, order, vi, pk));
        }
    }
    #[derive(Clone, Copy, PartialEq)]
    enum St {
        Alter(i8),
        Unknown,
    }
    for ((_, mi), mut all) in groups {
        let m = &cx.ms[mi];
        all.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
                .then(a.3.cmp(&b.3))
        });
        let mut state: HashMap<(StaffId, u8, i8), St> = HashMap::new();
        let mut i = 0;
        while i < all.len() {
            // Heads sounding together (chords, other voices; not successive graces) are
            // judged against the state before that moment; then the first of them in score
            // order sets the state of its pitch (LilyPond: `<c' cs'> c'` prints nothing on
            // the second c').
            let together = |e: &(Q, u8, VoiceId, usize)| {
                e.1 == 1
                    && tl.voices[e.2].events[cx.pieces[e.2][e.3].ev]
                        .grace
                        .is_none()
            };
            let mut j = i + 1;
            if together(&all[i]) {
                while j < all.len() && all[j].0 == all[i].0 && together(&all[j]) {
                    j += 1;
                }
            }
            let mut updates: Vec<((StaffId, u8, i8), St)> = Vec::new();
            for &(_, _, vi, pk) in &all[i..j] {
                let pc = &cx.pieces[vi][pk];
                let ev = &tl.voices[vi].events[pc.ev];
                let EvKind::Note(heads) = &ev.kind else {
                    continue;
                };
                let staff = ev.staff;
                let key = tl.staves[staff]
                    .keys
                    .iter()
                    .filter(|(t, _, _)| *t <= m.start.max(ev.onset))
                    .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
                    .map(|(_, _, k)| k.fifths)
                    .unwrap_or(0);
                let ka = notation::key_alters(key);
                let mut mine = Vec::with_capacity(heads.len());
                for h in heads {
                    if h.drum.is_some() {
                        mine.push(None);
                        continue;
                    }
                    let slot = (staff, h.pitch.step, h.pitch.octave);
                    let current = state
                        .get(&slot)
                        .copied()
                        .unwrap_or(St::Alter(ka[usize::from(h.pitch.step)]));
                    // A forced or cautionary sign prints on a tied note too (LilyPond).
                    let tied_in = pc.tie_in
                        || (h.tie_stop && pc.first && !h.tie_respelled && h.accidental.is_none());
                    let sign = if tied_in {
                        if current != St::Alter(h.pitch.alter) {
                            updates.push((slot, St::Unknown));
                        } else {
                            updates.push((slot, current));
                        }
                        None
                    } else {
                        let need = current != St::Alter(h.pitch.alter) || h.accidental.is_some();
                        let restore = matches!(current, St::Alter(prev)
                            if notation::restores_first(prev, h.pitch.alter))
                            && extra_natural(tl, staff, ev.onset);
                        updates.push((slot, St::Alter(h.pitch.alter)));
                        need.then(|| notation::accidental_name(h.pitch.alter, restore))
                    };
                    mine.push(sign);
                }
                cx.accidentals.insert((vi, pk), mine);
            }
            let mut set: Vec<(StaffId, u8, i8)> = Vec::new();
            for (slot, st) in updates {
                if !set.contains(&slot) {
                    set.push(slot);
                    state.insert(slot, st);
                }
            }
            i = j;
        }
    }
    Ok(())
}
