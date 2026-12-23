//! Notes of the performance: every voice's events played through the unfolded spans, with
//! ties merged, grace notes placed, articulations, slurs, ornaments and tremolos realized.
//!
//! The rules:
//! - grace notes before a note play on its beat and delay it; after-graces take the end of
//!   their main note (`\afterGrace` fraction);
//! - staccato plays half the length, staccatissimo a quarter, portato three quarters, marcato
//!   two thirds; slurred and unmarked notes play their full length (back to back; a slight
//!   overlap of slurred notes is an option for sample libraries);
//! - accent and marcato add velocity;
//! - trills (also the notes under a running trill line, not the one that ends it) alternate
//!   with the upper scale step of the key (a pitched trill's named note) at about twelve
//!   notes a second; mordents, prall and turns play their figure at that speed (a delayed turn
//!   at its moment; a compound prall or mordent sign from the upper note, or the lower with a
//!   hook from below, ending with the lower note after a mordent stroke or a closing hook),
//!   the auxiliary notes a little softer; tremolos repeat at the speed their strokes notate,
//!   each stroke as loud as the loudness curve at its moment;
//! - a glissando slides to its next note: by pitch bend over the whole note on sounds that
//!   slide (guitars, basses, bowed strings, voices, trombone) when the part plays nothing else
//!   meanwhile and the interval is at most an octave, else as steps (diatonic in the key on
//!   the harp, chromatic otherwise) through the last third of the note;
//! - an arpeggio rolls its chord from the lowest note (from the highest with a down arrow),
//!   about thirty milliseconds a note and at most half the chord's length; a connected
//!   arpeggio (`connectArpeggios`) rolls the chords of all staves at its moment as one; a
//!   bracket chord does not roll;
//! - a let-ring (l.v.) note sounds until the voice plays its next note;
//! - a pizz. note of bowed strings sounds as pizzicato strings (`technique.rs`).

use std::collections::HashMap;

use ariolos_musicxml::q::Q;
use ariolos_musicxml::timeline::{
    ArpeggioStyle, EvKind, Event, GraceInfo, Head, Mark, SPitch, Side, StaffId, Timeline,
    TremoloKind, Written,
};
use ariolos_musicxml::ExportError;

use crate::dynamics::{Curve, ACCENT_DECAY_SECONDS};
use crate::options::Strength;
use crate::technique::{self, Technique};
use crate::tempo::Folded;
use crate::unfold::Span;
use crate::Options;

type R<T> = Result<T, ExportError>;

/// Most notes one performance may hold.
pub const MAX_NOTES: usize = 2_000_000;
/// Most notes one ornament or tremolo expands into.
const MAX_FIGURE: i128 = 256;
/// Seconds per note of a trill or another ornament figure (about twelve a second).
const FIGURE_SECONDS: f64 = 0.085;
/// Delay between the notes of a rolled chord, in seconds.
const ARPEGGIO_SECONDS: f64 = 0.03;
/// Longest grace note, in seconds: slashed and unslashed.
const ACCIACCATURA_SECONDS: f64 = 0.07;
const GRACE_SECONDS: f64 = 0.12;
/// Longest overlap of a slurred note into the next one, in whole notes (with
/// `Options::legato_overlap`).
pub const LEGATO_OVERLAP: (i128, i128) = (1, 64);
/// Share of the written length a marcato plays.
const MARCATO_LENGTH: (i128, i128) = (2, 3);
/// Share of a stepped glissando's first note held before the steps.
const GLISS_HOLD: (i128, i128) = (2, 3);
/// Pitch-bend range in semitones the channels are set to.
pub const BEND_RANGE: i32 = 12;
/// Shortest step of a stepped glissando, in whole notes.
const GLISS_STEP: (i128, i128) = (1, 512);
/// Velocity added by an accent and a marcato.
const ACCENT: f64 = 16.0;
const MARCATO: f64 = 24.0;

#[derive(Debug, Clone)]
pub struct PNote {
    pub staff: StaffId,
    pub pitch: u8,
    /// Performance time in whole notes.
    pub on: Q,
    pub off: Q,
    pub velocity: u8,
    /// A glissando by pitch bend: semitones, reached at this moment.
    pub bend: Option<(i8, Q)>,
    /// An accented note: its loudness falls back to the curve by this moment.
    pub accent_until: Option<Q>,
    /// Played pizz. on bowed strings (the part's pizzicato channel).
    pub pizz: bool,
}

/// One played event of one voice.
#[derive(Debug, Clone)]
struct Played<'t> {
    ev: &'t Event,
    /// Performance onset and sounding length, before graces move them.
    orig_at: Q,
    at: Q,
    dur: Q,
}

#[derive(Debug, Clone)]
struct Building {
    staff: StaffId,
    /// The staff of its voice, whose loudness it follows.
    home: StaffId,
    pitch: u8,
    height: i32,
    on: Q,
    off: Q,
    velocity: f64,
    /// Start and length of the last tied piece, its articulation factor and whether it is
    /// slurred into the next note.
    last_at: Q,
    last_dur: Q,
    factor: Q,
    legato: bool,
    /// Ornament or tremolo of the first piece.
    figure: Option<Figure>,
    first_fold: Q,
    spelled: Option<SPitch>,
    drum: bool,
    /// The named upper note of a pitched trill.
    trill_aux: Option<SPitch>,
    let_ring: bool,
    /// General MIDI program (0-based) of the part at the note; pizzicato for a pizz. note.
    program: u8,
    pizz: bool,
    /// Glissando to the next note: its key and performance onset.
    gliss: Option<(u8, Q)>,
    /// Performance moment of a delayed turn.
    turn_at: Option<Q>,
    /// Accent or marcato.
    accented: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Figure {
    Trill,
    Mordent,
    Prall,
    /// A compound (long) prall or mordent sign: started from below, ending with the lower
    /// note (a mordent sign or a hook after it).
    Long {
        from_below: bool,
        ends_below: bool,
    },
    Turn,
    InvertedTurn,
    /// A turn after the note's start (inverted or not).
    DelayedTurn(bool),
    /// Repeated at this note value.
    Tremolo(Q),
}

/// Whole notes for `secs` seconds at `us` microseconds per quarter, on a 1/3840 grid.
fn whole_for_seconds(secs: f64, us: u32) -> R<Q> {
    let spw = 4.0 * f64::from(us) / 1e6;
    let units = (secs / spw * 3840.0).round().max(1.0);
    Q::new(units as i128, 3840)
}

fn written_len(w: Option<Written>) -> Q {
    let Some(w) = w else {
        return Q::new(1, 16).unwrap_or(Q::ONE);
    };
    let base = w.ty.length();
    let mut len = base;
    let mut add = base;
    for _ in 0..w.dots.min(8) {
        add = add.div(Q::int(2)).unwrap_or(Q::ZERO);
        len = len.add(add).unwrap_or(len);
    }
    len
}

fn last_at<T: Copy>(list: &[(Q, usize, T)], t: Q) -> Option<T> {
    list.iter()
        .filter(|(m, _, _)| *m <= t)
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|x| x.2)
}

/// Accidental the key signature gives a step (quarter tones).
fn key_alter(fifths: i32, step: u8) -> i8 {
    const SHARPS: [u8; 7] = [3, 0, 4, 1, 5, 2, 6];
    const FLATS: [u8; 7] = [6, 2, 5, 1, 4, 0, 3];
    if fifths > 0 {
        let n = fifths.min(7) as usize;
        if SHARPS[..n].contains(&step) {
            return 2;
        }
    } else if fifths < 0 {
        let n = (-fifths).min(7) as usize;
        if FLATS[..n].contains(&step) {
            return -2;
        }
    }
    0
}

fn neighbour(p: SPitch, up: bool, fifths: i32) -> SPitch {
    let d = i32::from(p.step) + i32::from(p.octave) * 7 + if up { 1 } else { -1 };
    let step = d.rem_euclid(7) as u8;
    SPitch {
        step,
        alter: key_alter(fifths, step),
        octave: d.div_euclid(7) as i8,
    }
}

/// MIDI key of a written pitch plus a transposition in semitones.
fn midi_key(p: SPitch, shift: i32) -> Option<u8> {
    let k = p.height().div_euclid(2) + 12 + shift;
    u8::try_from(k).ok().filter(|k| *k <= 127)
}

/// A glissando to realize once all notes are known: the start note's index in the output,
/// the target key, the steps it would pass and the moment it reaches the target.
struct Glide {
    note: usize,
    to: u8,
    steps: Vec<u8>,
    end: Q,
    slides: bool,
}

struct Ctx<'a> {
    tl: &'a Timeline,
    /// (port, channel) per part.
    channels: &'a [(u8, u8)],
    glides: Vec<Glide>,
    curves: &'a [Curve],
    tempo: &'a Folded,
    opts: &'a Options,
    /// Per part.
    strength: &'a [Strength],
    /// pizz. and arco words (expressive reading only).
    technique: Option<&'a Technique>,
    rolls: Rolls,
    out: Vec<PNote>,
}

/// The chords one connected arpeggio rolls, per part and moment: their pitch heights,
/// sorted, and the shortest chord's length.
type Rolls = HashMap<(usize, Q), (Vec<i32>, Q)>;

fn connected_rolls(tl: &Timeline) -> Rolls {
    let mut out: Rolls = HashMap::new();
    for v in tl.voices.iter().filter(|v| !v.null) {
        for ev in &v.events {
            let EvKind::Note(heads) = &ev.kind else {
                continue;
            };
            let connected = ev.marks.iter().any(|m| {
                matches!(m, Mark::Arpeggiate(a) if !a.per_staff && a.style != ArpeggioStyle::Bracket)
            });
            if !connected || ev.grace.is_some() {
                continue;
            }
            let group = out
                .entry((v.part, ev.onset))
                .or_insert((Vec::new(), ev.dur));
            group.0.extend(heads.iter().map(|h| h.pitch.height()));
            group.1 = group.1.min(ev.dur);
        }
    }
    for (heights, _) in out.values_mut() {
        heights.sort_unstable();
    }
    out
}

impl Ctx<'_> {
    fn shift(&self, staff: StaffId, t: Q) -> i32 {
        last_at(&self.tl.staves[staff].transpositions, t)
            .map_or(0, |tr| tr.chromatic + 12 * tr.octave)
    }

    fn fifths(&self, staff: StaffId, t: Q) -> i32 {
        last_at(&self.tl.staves[staff].keys, t).map_or(0, |k| k.fifths)
    }

    /// General MIDI program (0-based) of the staff's part at score moment `t`.
    fn program(&self, staff: StaffId, t: Q) -> u8 {
        self.tl.parts[self.tl.staves[staff].part]
            .midi_at(t)
            .and_then(ariolos_musicxml::gm_program)
            .map_or(0, |p| (p.max(1) - 1) as u8)
    }

    /// Velocity of `ev` in a voice of staff `home`: the voice's dynamics go with it to the
    /// other staff.
    fn velocity(&self, ev: &Event, home: StaffId) -> f64 {
        let curve = &self.curves[home];
        let mut v = curve
            .attack(ev.onset)
            .unwrap_or_else(|| curve.level(ev.onset));
        let accents = self
            .strength
            .get(self.tl.staves[ev.staff].part)
            .map_or(1.0, |s| s.accents);
        for m in &ev.marks {
            match m {
                Mark::Articulation("accent") => v += ACCENT * accents,
                Mark::Articulation("strong-accent") => v += MARCATO * accents,
                _ => {}
            }
        }
        if ev.grace.is_some() {
            v -= 8.0;
        }
        v
    }

    /// Velocity of a repeated stroke of `n` (tremolo, trill) at performance moment `on`: the
    /// loudness curve there, with the note's own accent or grace offset, so a roll under a
    /// hairpin follows it.
    fn stroke_velocity(&self, n: &Building, on: Q) -> R<f64> {
        let curve = &self.curves[n.home];
        let first = curve
            .attack(n.first_fold)
            .unwrap_or_else(|| curve.level(n.first_fold));
        let t = n.first_fold.add(on.sub(n.on)?)?;
        Ok(curve.loudness(t) + (n.velocity - first))
    }

    fn push(&mut self, n: PNote) -> R<()> {
        if self.out.len() >= MAX_NOTES {
            return Err(ExportError::limit("the performance has too many notes"));
        }
        self.out.push(n);
        Ok(())
    }
}

fn factor(ev: &Event) -> R<Q> {
    let mut f = Q::ONE;
    for m in &ev.marks {
        let g = match m {
            Mark::Articulation("staccato") => Q::new(1, 2)?,
            Mark::Articulation("staccatissimo") => Q::new(1, 4)?,
            Mark::Articulation("detached-legato") => Q::new(3, 4)?,
            Mark::Articulation("strong-accent") => Q::new(MARCATO_LENGTH.0, MARCATO_LENGTH.1)?,
            _ => continue,
        };
        f = f.min(g);
    }
    Ok(f)
}

fn figure_of(ev: &Event) -> Option<Figure> {
    for m in &ev.marks {
        match m {
            Mark::Ornament("trill-mark") => return Some(Figure::Trill),
            Mark::Mordent {
                inverted,
                long,
                approach,
                departure,
            } => {
                return Some(match (inverted, long) {
                    (_, true) => Figure::Long {
                        from_below: *approach == Some("below"),
                        ends_below: !*inverted || departure.is_some(),
                    },
                    (true, false) => Figure::Prall,
                    (false, false) => Figure::Mordent,
                })
            }
            Mark::Ornament("turn") => return Some(Figure::Turn),
            Mark::Ornament("inverted-turn") => return Some(Figure::InvertedTurn),
            Mark::Ornament("delayed-turn") => return Some(Figure::DelayedTurn(false)),
            Mark::Ornament("delayed-inverted-turn") => return Some(Figure::DelayedTurn(true)),
            Mark::Tremolo(TremoloKind::Single, beams) => {
                let value = Q::new(1, 1i128 << ((*beams).clamp(1, 8) + 2)).ok()?;
                return Some(Figure::Tremolo(value));
            }
            _ => {}
        }
    }
    None
}

fn two_note_tremolo(ev: &Event) -> Option<(TremoloKind, u32)> {
    ev.marks.iter().find_map(|m| match m {
        Mark::Tremolo(k @ (TremoloKind::Start | TremoloKind::Stop), b) => Some((*k, *b)),
        _ => None,
    })
}

/// Places grace notes (expressive; the reference reading plays none).
fn place_graces(seq: &mut Vec<Played>, ctx: &Ctx) -> R<()> {
    if !ctx.opts.expressive {
        return Ok(());
    }
    let mut i = 0;
    while i < seq.len() {
        let Some(g) = seq[i].ev.grace else {
            i += 1;
            continue;
        };
        let t = seq[i].orig_at;
        let mut j = i;
        while j < seq.len()
            && seq[j].orig_at == t
            && seq[j].ev.grace.is_some_and(|h| h.after == g.after)
        {
            j += 1;
        }
        let n = (j - i) as i128;
        if g.after {
            after_graces(seq, i, j, g, ctx)?;
        } else {
            let us = ctx.tempo.at(seq[i].ev.onset);
            let cap = whole_for_seconds(
                if g.slash {
                    ACCIACCATURA_SECONDS
                } else {
                    GRACE_SECONDS
                },
                us,
            )?;
            let main =
                (j < seq.len() && seq[j].orig_at == t && matches!(seq[j].ev.kind, EvKind::Note(_)))
                    .then_some(j);
            let room = main.map_or(Q::ZERO, |m| seq[m].dur);
            let share = if room.is_zero() {
                None
            } else {
                Some(room.div(Q::int((2 * n) as i64))?)
            };
            let mut cur = t;
            for p in &mut seq[i..j] {
                let mut len = written_len(p.ev.written).min(cap);
                if let Some(s) = share {
                    len = len.min(s);
                }
                p.at = cur;
                p.dur = len;
                cur = cur.add(len)?;
            }
            if let Some(m) = main {
                let used = cur.sub(t)?;
                seq[m].at = cur;
                seq[m].dur = seq[m].dur.sub(used)?;
            }
        }
        i = j;
    }
    Ok(())
}

fn after_graces(seq: &mut [Played], i: usize, j: usize, g: GraceInfo, ctx: &Ctx) -> R<()> {
    let t = seq[i].orig_at;
    let n = (j - i) as i64;
    let main = (0..i).rev().find(|&k| {
        seq[k].ev.grace.is_none()
            && matches!(seq[k].ev.kind, EvKind::Note(_))
            && seq[k].at.add(seq[k].dur).is_ok_and(|e| e == t)
    });
    let (start, len) = match main {
        Some(m) => {
            let pct = i128::from(g.steal_previous.unwrap_or(25).min(100));
            let steal = seq[m].dur.mul(Q::new(pct, 100)?)?;
            seq[m].dur = seq[m].dur.sub(steal)?;
            (t.sub(steal)?, steal.div(Q::int(n))?)
        }
        None => {
            let us = ctx.tempo.at(seq[i].ev.onset);
            (t, whole_for_seconds(ACCIACCATURA_SECONDS, us)?)
        }
    };
    let mut cur = start;
    for p in seq.iter_mut().take(j).skip(i) {
        p.at = cur;
        p.dur = len;
        cur = cur.add(len)?;
    }
    Ok(())
}

/// The voice's events in playing order for the given spans.
fn played<'t>(events: &'t [Event], order: &[usize], spans: &[Span]) -> R<Vec<Played<'t>>> {
    let mut out = Vec::new();
    for s in spans {
        let lo = order.partition_point(|&i| events[i].onset < s.from);
        let hi = order.partition_point(|&i| events[i].onset <= s.to);
        for &i in &order[lo..hi] {
            let e = &events[i];
            let after = e.grace.is_some_and(|g| g.after);
            let inside = if after {
                e.onset > s.from && e.onset <= s.to
            } else {
                e.onset >= s.from && e.onset < s.to
            };
            if !inside || matches!(e.kind, EvKind::Skip) {
                continue;
            }
            let at = s.at.add(e.onset.sub(s.from)?)?;
            out.push(Played {
                ev: e,
                orig_at: at,
                at,
                dur: e.dur,
            });
            if out.len() > MAX_NOTES {
                return Err(ExportError::limit("the performance has too many notes"));
            }
        }
    }
    Ok(out)
}

fn voice(ctx: &mut Ctx, vid: usize, events: &[Event], spans: &[Span]) -> R<()> {
    let mut order: Vec<usize> = (0..events.len()).collect();
    order.sort_by(|a, b| events[*a].onset.cmp(&events[*b].onset).then(a.cmp(b)));
    let mut seq = played(events, &order, spans)?;
    place_graces(&mut seq, ctx)?;

    let mut notes: Vec<Building> = Vec::new();
    // Notes waiting for a tie: (pitch height, note index, original end).
    let mut ties: Vec<(i32, usize, Q)> = Vec::new();
    let mut slurs: Vec<u32> = Vec::new();
    // Notes a glissando starts from, waiting for the next note.
    let mut gliss_from: Vec<usize> = Vec::new();
    // Two-note tremolo: first chord's note indices and stroke value.
    let mut trem_open: Option<(Vec<usize>, u32)> = None;
    let mut trem_pairs: Vec<(Vec<usize>, Vec<usize>, u32)> = Vec::new();
    // Ariolos draws an open trill to the end of the voice. A stop on a
    // later note ends it before that note, even if a new line starts there.
    let mut trill_line = false;
    for p in &seq {
        let ev = p.ev;
        let mut starts_trill = false;
        for m in &ev.marks {
            match m {
                Mark::Slur(Side::Start, n) => slurs.push(*n),
                Mark::Slur(Side::Stop, n) => slurs.retain(|x| x != n),
                Mark::TrillSpan(Side::Stop) => trill_line = false,
                Mark::TrillSpan(Side::Start) => starts_trill = true,
                _ => {}
            }
        }
        let in_trill = trill_line && ev.grace.is_none();
        if starts_trill {
            trill_line = true;
        }
        // A rest or after-graces between tied notes break the tie (LilyPond strikes the note
        // again); grace notes before the continuation do not.
        let EvKind::Note(heads) = &ev.kind else {
            ties.clear();
            continue;
        };
        if let Some(g) = ev.grace {
            if g.after {
                ties.clear();
            }
            if !ctx.opts.expressive {
                continue;
            }
        }
        let staff = ev.staff;
        let shift = ctx.shift(staff, ev.onset);
        let fac = if ctx.opts.expressive {
            factor(ev)?
        } else {
            Q::ONE
        };
        let legato = ctx.opts.expressive && !slurs.is_empty() && ev.grace.is_none();
        let velocity = ctx.velocity(ev, ctx.tl.voices[vid].home);
        let figure = if ctx.opts.expressive {
            figure_of(ev).or(in_trill.then_some(Figure::Trill))
        } else {
            None
        };
        let mut still: Vec<(i32, usize, Q)> = Vec::new();
        let mut made: Vec<usize> = Vec::new();
        let orig_end = p.orig_at.add(ev.dur)?;
        let trill_aux = ev.marks.iter().find_map(|m| match m {
            Mark::TrillPitch(aux) => Some(*aux),
            _ => None,
        });
        let let_ring = ctx.opts.expressive && ev.marks.contains(&Mark::LetRing);
        let mut program = ctx.program(staff, ev.onset);
        let pizz =
            technique::bowed(program) && ctx.technique.is_some_and(|t| t.pizz(vid, ev.onset));
        if pizz {
            program = technique::PIZZICATO;
        }
        let accented = ctx.opts.expressive
            && ev.grace.is_none()
            && ev.marks.iter().any(|m| {
                matches!(
                    m,
                    Mark::Articulation("accent") | Mark::Articulation("strong-accent")
                )
            });
        let turn_at = match ev.turn_at {
            Some(t) if ctx.opts.expressive => Some(p.at.add(t.sub(ev.onset)?)?),
            _ => None,
        };
        let roll = if ctx.opts.expressive {
            roll_delays(ctx, ev, heads, p.dur)?
        } else {
            Vec::new()
        };
        for (k, h) in heads.iter().enumerate() {
            let let_ring = let_ring || (ctx.opts.expressive && h.let_ring);
            let (pitch, height) = match h.drum {
                // A drum without a General MIDI key (tam-tam) is silent, as in LilyPond.
                Some((_, key, _)) => (key, key.map_or(0, |k| i32::from(k) * 2)),
                None => (midi_key(h.pitch, shift), h.pitch.height()),
            };
            let Some(pitch) = pitch else { continue };
            let cont = if (h.tie_stop || h.repeat_tie) && ev.grace.is_none() {
                ties.iter()
                    .position(|(hh, _, end)| *hh == height && *end == p.orig_at)
            } else {
                None
            };
            let idx = match cont {
                Some(c) => {
                    let (_, idx, _) = ties.remove(c);
                    let n = &mut notes[idx];
                    n.off = p.at.add(p.dur)?;
                    n.last_at = p.at;
                    n.last_dur = p.dur;
                    n.factor = fac;
                    n.legato = legato;
                    // Only the release of the last tied head can let the chain ring.
                    n.let_ring = let_ring;
                    idx
                }
                None => {
                    let delay = roll.get(k).copied().unwrap_or(Q::ZERO);
                    notes.push(Building {
                        staff,
                        home: ctx.tl.voices[vid].home,
                        pitch,
                        height,
                        on: p.at.add(delay)?,
                        off: p.at.add(p.dur)?,
                        velocity,
                        last_at: p.at,
                        last_dur: p.dur,
                        factor: fac,
                        legato,
                        figure,
                        first_fold: ev.onset,
                        spelled: h.drum.is_none().then_some(h.pitch),
                        drum: h.drum.is_some(),
                        trill_aux,
                        let_ring,
                        program,
                        pizz,
                        gliss: None,
                        turn_at,
                        accented,
                    });
                    notes.len() - 1
                }
            };
            made.push(idx);
            if h.tie_start && ev.grace.is_none() {
                still.push((height, idx, orig_end));
            }
        }
        if ev.grace.is_none() {
            ties = still;
        }
        // A glissando ends on the voice's next note, head to head in written order.
        if ctx.opts.expressive {
            if ev.marks.contains(&Mark::Glissando(Side::Stop)) {
                for (k, &from) in std::mem::take(&mut gliss_from).iter().enumerate() {
                    if let Some(&to) = made.get(k) {
                        if from != to && !notes[from].drum && !notes[to].drum {
                            notes[from].gliss = Some((notes[to].pitch, p.at));
                        }
                    }
                }
            }
            if ev.marks.contains(&Mark::Glissando(Side::Start)) {
                gliss_from = made.clone();
            }
        }
        if let Some((kind, beams)) = two_note_tremolo(ev) {
            match kind {
                TremoloKind::Start => trem_open = Some((made, beams)),
                _ => {
                    if let Some((first, b)) = trem_open.take() {
                        trem_pairs.push((first, made, b.max(beams)));
                    }
                }
            }
        }
    }

    finish(ctx, &mut notes, &seq)?;
    let_ring(&mut notes, &seq, spans)?;
    // Two-note tremolos alternate their chords over both lengths.
    let mut consumed = vec![false; notes.len()];
    for (a, b, beams) in &trem_pairs {
        let (Some(&fa), Some(&fb)) = (a.first(), b.first()) else {
            continue;
        };
        let start = notes[fa].on;
        let end = notes[fb].off;
        let value = Q::new(1, 1i128 << ((*beams).clamp(1, 8) + 2))?;
        let pieces = pieces(start, end, value)?;
        for (k, (on, off)) in pieces.iter().enumerate() {
            let chord = if k % 2 == 0 { a } else { b };
            for &i in chord {
                let n = &notes[i];
                let v = if k == 0 {
                    n.velocity
                } else {
                    ctx.stroke_velocity(n, *on)?
                };
                ctx.push(PNote {
                    staff: n.staff,
                    pitch: n.pitch,
                    on: *on,
                    off: *off,
                    velocity: vel(v),
                    bend: None,
                    accent_until: None,
                    pizz: n.pizz,
                })?;
            }
        }
        for &i in a.iter().chain(b.iter()) {
            consumed[i] = true;
        }
    }
    for (i, n) in notes.iter().enumerate() {
        if consumed[i] {
            continue;
        }
        expand(ctx, n)?;
    }
    Ok(())
}

fn vel(v: f64) -> u8 {
    v.round().clamp(1.0, 127.0) as u8
}

/// Applies articulation lengths and legato overlaps.
fn finish(ctx: &Ctx, notes: &mut [Building], seq: &[Played]) -> R<()> {
    if !ctx.opts.expressive {
        return Ok(());
    }
    // Onsets of each moment's notes, for the legato check.
    let mut by_onset: HashMap<Q, Vec<(i32, Q)>> = HashMap::new();
    for p in seq {
        if let EvKind::Note(heads) = &p.ev.kind {
            for h in heads {
                by_onset
                    .entry(p.at)
                    .or_default()
                    .push((h.pitch.height(), p.dur));
            }
        }
    }
    for n in notes.iter_mut() {
        if n.factor < Q::ONE {
            n.off = n.last_at.add(n.last_dur.mul(n.factor)?)?;
            continue;
        }
        if !n.legato || n.drum || !ctx.opts.legato_overlap {
            continue;
        }
        let Some(next) = by_onset.get(&n.off) else {
            continue;
        };
        if next.iter().any(|(h, _)| *h == n.height) {
            continue;
        }
        let shortest = next.iter().map(|(_, d)| *d).min().unwrap_or(Q::ZERO);
        let overlap = Q::new(LEGATO_OVERLAP.0, LEGATO_OVERLAP.1)?.min(shortest.div(Q::int(4))?);
        n.off = n.off.add(overlap)?;
    }
    Ok(())
}

/// Onset delays of a rolled chord's heads (empty when it does not roll): upwards from the
/// lowest note, downwards with a down arrow, all within half the chord's length. A connected
/// roll ranks the heads among the chords of every staff of the part at that moment.
fn roll_delays(ctx: &Ctx, ev: &Event, heads: &[Head], dur: Q) -> R<Vec<Q>> {
    let arpeggio = ev.marks.iter().find_map(|m| match m {
        Mark::Arpeggiate(a) => Some(*a),
        _ => None,
    });
    let Some(arpeggio) = arpeggio else {
        return Ok(Vec::new());
    };
    if arpeggio.style == ArpeggioStyle::Bracket || ev.grace.is_some() {
        return Ok(Vec::new());
    }
    let group = if arpeggio.per_staff {
        None
    } else {
        ctx.rolls.get(&(ctx.tl.staves[ev.staff].part, ev.onset))
    };
    let (all, shortest) = match group {
        Some((heights, shortest)) => (heights.clone(), (*shortest).min(dur)),
        None => {
            let mut heights: Vec<i32> = heads.iter().map(|h| h.pitch.height()).collect();
            heights.sort_unstable();
            (heights, dur)
        }
    };
    let n = all.len();
    if n < 2 {
        return Ok(Vec::new());
    }
    let gaps = Q::int((n - 1) as i64);
    let step = whole_for_seconds(ARPEGGIO_SECONDS, ctx.tempo.at(ev.onset))?
        .min(shortest.div(Q::int(2))?.div(gaps)?);
    let mut out = Vec::with_capacity(heads.len());
    for h in heads {
        let height = h.pitch.height();
        // Heads of one height start together.
        let rank = if arpeggio.style == ArpeggioStyle::Down {
            n - all.partition_point(|x| *x <= height)
        } else {
            all.partition_point(|x| *x < height)
        };
        out.push(step.mul(Q::int(rank as i64))?);
    }
    Ok(out)
}

/// Let-ring notes sound on until the voice's next note (or the end of the performance).
fn let_ring(notes: &mut [Building], seq: &[Played], spans: &[Span]) -> R<()> {
    if !notes.iter().any(|n| n.let_ring) {
        return Ok(());
    }
    let mut onsets: Vec<Q> = seq
        .iter()
        .filter(|p| matches!(p.ev.kind, EvKind::Note(_)) && p.ev.grace.is_none())
        .map(|p| p.at)
        .collect();
    onsets.sort();
    let mut end = Q::ZERO;
    for s in spans {
        end = end.max(s.at.add(s.to.sub(s.from)?)?);
    }
    for n in notes.iter_mut().filter(|n| n.let_ring) {
        let i = onsets.partition_point(|t| *t <= n.last_at);
        let next = onsets.get(i).copied().unwrap_or(end);
        n.off = n.off.max(next);
    }
    Ok(())
}

/// `[start, end)` cut into pieces of `value` (at most [`MAX_FIGURE`]); the last piece takes
/// the remainder.
fn pieces(start: Q, end: Q, value: Q) -> R<Vec<(Q, Q)>> {
    let len = end.sub(start)?;
    let mut value = value;
    while len.floor_div(value)? > MAX_FIGURE {
        value = value.mul(Q::int(2))?;
    }
    let n = len.floor_div(value)?.max(1);
    let mut out = Vec::with_capacity(n as usize);
    for k in 0..n {
        let on = start.add(value.mul(Q::new(k, 1)?)?)?;
        let off = if k + 1 == n { end } else { on.add(value)? };
        out.push((on, off));
    }
    Ok(out)
}

/// `[start, end)` cut into `n` equal pieces.
fn equal_pieces(start: Q, end: Q, n: i128) -> R<Vec<(Q, Q)>> {
    let len = end.sub(start)?;
    let mut out = Vec::with_capacity(n.max(0) as usize);
    for k in 0..n {
        let on = start.add(len.mul(Q::new(k, n)?)?)?;
        let off = if k + 1 == n {
            end
        } else {
            start.add(len.mul(Q::new(k + 1, n)?)?)?
        };
        out.push((on, off));
    }
    Ok(out)
}

/// General MIDI programs (0-based) that slide by pitch bend: guitars, basses, bowed strings,
/// voices, trombone.
fn slides(program: u8) -> bool {
    matches!(program, 24..=44 | 48..=54 | 57)
}

/// Registers a glissando from `n`, the next note pushed, to the key `to` reached at `at`.
fn glide(ctx: &mut Ctx, n: &Building, to: u8, at: Q) -> R<()> {
    let end = n.off.min(at);
    if end <= n.on || to == n.pitch {
        return Ok(());
    }
    let up = to > n.pitch;
    let mut steps = Vec::new();
    if n.program == 46 {
        // The harp glides through the scale of its key.
        if let Some(mut sp) = n.spelled {
            let shift = ctx.shift(n.staff, n.first_fold);
            let fifths = ctx.fifths(n.staff, n.first_fold);
            while (steps.len() as i128) < MAX_FIGURE {
                sp = neighbour(sp, up, fifths);
                let Some(k) = midi_key(sp, shift) else { break };
                if (up && k >= to) || (!up && k <= to) {
                    break;
                }
                steps.push(k);
            }
        }
    } else {
        let mut k = n.pitch;
        while (steps.len() as i128) < MAX_FIGURE {
            k = if up { k + 1 } else { k - 1 };
            if k == to {
                break;
            }
            steps.push(k);
        }
    }
    let interval = (i32::from(to) - i32::from(n.pitch)).abs();
    ctx.glides.push(Glide {
        note: ctx.out.len(),
        to,
        steps,
        end,
        slides: slides(n.program) && interval <= BEND_RANGE,
    });
    Ok(())
}

/// Realizes the registered glissandi: a pitch bend when the part's channel plays nothing else
/// while the note sounds, else steps through the last third of the note.
fn glissandi(ctx: &mut Ctx) -> R<()> {
    let glides = std::mem::take(&mut ctx.glides);
    if glides.is_empty() {
        return Ok(());
    }
    let channel = |staff: StaffId| ctx.channels.get(ctx.tl.staves[staff].part).copied();
    // Per channel: notes by onset, and over each prefix the two latest ends.
    type Best = [(Q, usize); 2];
    type Onsets = (Vec<(Q, usize)>, Vec<Best>);
    let mut by_channel: HashMap<(u8, u8), Onsets> = HashMap::new();
    for (i, n) in ctx.out.iter().enumerate() {
        // pizz. notes sound on the part's other channel.
        if let Some(c) = channel(n.staff).filter(|_| !n.pizz) {
            by_channel.entry(c).or_default().0.push((n.on, i));
        }
    }
    for (list, best) in by_channel.values_mut() {
        list.sort();
        let mut b: Best = [(Q::ZERO, usize::MAX); 2];
        for &(_, i) in list.iter() {
            let off = ctx.out[i].off;
            if off > b[0].0 || b[0].1 == usize::MAX {
                b = [(off, i), b[0]];
            } else if off > b[1].0 || b[1].1 == usize::MAX {
                b[1] = (off, i);
            }
            best.push(b);
        }
    }
    let gap = Q::new(GLISS_STEP.0, GLISS_STEP.1)?;
    let hold = Q::new(GLISS_HOLD.0, GLISS_HOLD.1)?;
    for g in glides {
        let n = ctx.out[g.note].clone();
        let alone = channel(n.staff)
            .and_then(|c| by_channel.get(&c))
            .is_some_and(|(list, best)| {
                let k = list.partition_point(|(on, _)| *on < n.off);
                let Some(b) = k.checked_sub(1).map(|k| best[k]) else {
                    return true;
                };
                let other = if b[0].1 == g.note { b[1] } else { b[0] };
                other.1 == usize::MAX || other.0 <= n.on
            });
        if g.slides && alone {
            let semis = i32::from(g.to) - i32::from(n.pitch);
            ctx.out[g.note].bend = Some((semis as i8, g.end));
            continue;
        }
        if g.steps.is_empty() {
            continue;
        }
        let start = n.on.add(g.end.sub(n.on)?.mul(hold)?)?;
        let room = g.end.sub(start)?.floor_div(gap)?.max(1);
        let count = (g.steps.len() as i128).min(room);
        let picked: Vec<u8> = (0..count)
            .map(|k| g.steps[(k * g.steps.len() as i128 / count) as usize])
            .collect();
        ctx.out[g.note].off = start;
        for (k, (on, off)) in equal_pieces(start, g.end, count)?.into_iter().enumerate() {
            ctx.push(PNote {
                pitch: picked[k],
                on,
                off,
                bend: None,
                accent_until: None,
                ..n.clone()
            })?;
        }
    }
    Ok(())
}

fn expand(ctx: &mut Ctx, n: &Building) -> R<()> {
    let plain = PNote {
        staff: n.staff,
        pitch: n.pitch,
        on: n.on,
        off: n.off,
        velocity: vel(n.velocity),
        bend: None,
        accent_until: None,
        pizz: n.pizz,
    };
    let Some(fig) = n.figure else {
        if let Some((to, at)) = n.gliss {
            glide(ctx, n, to, at)?;
        }
        let accent_until = if n.accented {
            let decay = whole_for_seconds(ACCENT_DECAY_SECONDS, ctx.tempo.at(n.first_fold))?;
            Some(n.on.add(decay)?)
        } else {
            None
        };
        return ctx.push(PNote {
            accent_until,
            ..plain
        });
    };
    let len = n.off.sub(n.on)?;
    if let Figure::Tremolo(value) = fig {
        for (k, (on, off)) in pieces(n.on, n.off, value)?.into_iter().enumerate() {
            let v = if k == 0 {
                n.velocity
            } else {
                ctx.stroke_velocity(n, on)?
            };
            ctx.push(PNote {
                on,
                off,
                velocity: vel(v),
                ..plain.clone()
            })?;
        }
        return Ok(());
    }
    let (Some(spelled), false) = (n.spelled, n.drum) else {
        return ctx.push(plain);
    };
    // About twelve notes a second at the tempo of the ornament's beat.
    let us = ctx.tempo.at(n.first_fold);
    let r = whole_for_seconds(FIGURE_SECONDS, us)?;
    let shift = ctx.shift(n.staff, n.first_fold);
    let fifths = ctx.fifths(n.staff, n.first_fold);
    let upper = midi_key(
        n.trill_aux.unwrap_or(neighbour(spelled, true, fifths)),
        shift,
    )
    .unwrap_or(n.pitch);
    let lower = midi_key(neighbour(spelled, false, fifths), shift).unwrap_or(n.pitch);
    // The ornament's first note and its main notes at the note's velocity, the auxiliary
    // notes a little softer.
    let soft = |pitch: u8, first: bool, v: f64| {
        if first || pitch == n.pitch {
            v
        } else {
            v - 6.0
        }
    };
    let (figure, start): (Vec<u8>, Q) = match fig {
        Figure::Trill => {
            // An odd count of equal notes, so the trill ends on its main note; the seconds
            // follow the tempo through the note (a ritardando, a fermata).
            let secs = ctx.tempo.seconds(n.first_fold, n.first_fold.add(len)?);
            let mut count = ((secs / FIGURE_SECONDS).round() as i128).min(MAX_FIGURE);
            if count % 2 == 0 {
                count -= 1;
            }
            if count < 3 {
                return ctx.push(plain);
            }
            for (k, (on, off)) in equal_pieces(n.on, n.off, count)?.into_iter().enumerate() {
                let base = if k == 0 {
                    n.velocity
                } else {
                    ctx.stroke_velocity(n, on)?
                };
                let pitch = if k % 2 == 0 { n.pitch } else { upper };
                ctx.push(PNote {
                    pitch,
                    on,
                    off,
                    velocity: vel(soft(pitch, k == 0, base)),
                    ..plain.clone()
                })?;
            }
            return Ok(());
        }
        Figure::Mordent => (vec![n.pitch, lower], n.on),
        Figure::Prall => (vec![n.pitch, upper], n.on),
        // A long sign trills from the upper note (from below with an approach from below).
        Figure::Long {
            from_below,
            ends_below,
        } => {
            let mut f = vec![if from_below { lower } else { upper }, n.pitch, upper];
            if ends_below {
                f.extend([n.pitch, lower]);
            }
            (f, n.on)
        }
        Figure::Turn => (vec![upper, n.pitch, lower], n.on),
        Figure::InvertedTurn => (vec![lower, n.pitch, upper], n.on),
        Figure::DelayedTurn(inverted) => {
            // The main note, then the turn at its moment (at the latest where it still fits).
            let figure = if inverted {
                vec![lower, n.pitch, upper]
            } else {
                vec![upper, n.pitch, lower]
            };
            let need = r.mul(Q::int(4))?;
            if len < need.add(r)? {
                return ctx.push(plain);
            }
            let start = n
                .turn_at
                .unwrap_or(n.on.add(len.div(Q::int(2))?)?)
                .max(n.on.add(r)?)
                .min(n.off.sub(need)?);
            ctx.push(PNote {
                off: start,
                ..plain.clone()
            })?;
            (figure, start)
        }
        Figure::Tremolo(_) => unreachable!("handled above"),
    };
    let k = figure.len() as i64;
    if n.off.sub(start)? < r.mul(Q::int(k + 1))? {
        return ctx.push(plain);
    }
    let delayed = start > n.on;
    let mut on = start;
    for (i, pitch) in figure.into_iter().enumerate() {
        let off = on.add(r)?;
        ctx.push(PNote {
            pitch,
            on,
            off,
            velocity: vel(soft(pitch, i == 0 && !delayed, n.velocity)),
            ..plain.clone()
        })?;
        on = off;
    }
    ctx.push(PNote { on, ..plain })
}

/// Where the parts sound: (port, channel) per part, and the pizz. and arco words.
pub struct Routing<'a> {
    pub channels: &'a [(u8, u8)],
    pub technique: Option<&'a Technique>,
}

/// All notes of the performance, unsorted.
pub fn notes(
    tl: &Timeline,
    spans: &[Span],
    curves: &[Curve],
    tempo: &Folded,
    opts: &Options,
    strength: &[Strength],
    routing: &Routing,
) -> R<Vec<PNote>> {
    let mut ctx = Ctx {
        tl,
        channels: routing.channels,
        glides: Vec::new(),
        curves,
        tempo,
        opts,
        strength,
        technique: routing.technique,
        rolls: if opts.expressive {
            connected_rolls(tl)
        } else {
            HashMap::new()
        },
        out: Vec::new(),
    };
    for (k, v) in tl.voices.iter().enumerate() {
        // A NullVoice only aligns lyrics (LilyPond plays it neither).
        if v.null {
            continue;
        }
        if v.events.iter().any(|e| matches!(e.kind, EvKind::Note(_))) {
            voice(&mut ctx, k, &v.events, spans)?;
        }
    }
    glissandi(&mut ctx)?;
    Ok(ctx.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_follow_the_key() {
        let fs = SPitch {
            step: 3,
            alter: 2,
            octave: 4,
        };
        // In G major the step above F sharp is G, below it E.
        let up = neighbour(fs, true, 1);
        assert_eq!((up.step, up.alter), (4, 0));
        let b = SPitch {
            step: 6,
            alter: 0,
            octave: 3,
        };
        // In F major the step above A (below B) is B flat; above B it wraps to C.
        let above_b = neighbour(b, true, -1);
        assert_eq!((above_b.step, above_b.octave), (0, 4));
        let a = SPitch {
            step: 5,
            alter: 0,
            octave: 4,
        };
        assert_eq!(neighbour(a, true, -1).alter, -2);
    }

    #[test]
    fn pieces_are_bounded_and_cover_the_note() {
        let ps = pieces(Q::ZERO, Q::ONE, Q::new(1, 1024).unwrap()).unwrap();
        assert!(ps.len() as i128 <= MAX_FIGURE);
        assert_eq!(ps.first().unwrap().0, Q::ZERO);
        assert_eq!(ps.last().unwrap().1, Q::ONE);
    }

    #[test]
    fn middle_c_is_sixty() {
        let c = SPitch {
            step: 0,
            alter: 0,
            octave: 4,
        };
        assert_eq!(midi_key(c, 0), Some(60));
        assert_eq!(midi_key(c, -2), Some(58));
    }
}
