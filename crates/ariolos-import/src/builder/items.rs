//! The items of one stream's measure: grace notes, timed events and tuplets, the order of
//! post-events and the durations they are written in.

use std::num::NonZeroU32;

use ariolos_score::model::{
    Base, Chord, ChordNote, Dots, Duration, FingeringValue, Grace, GraceKind, Item, Note, Post,
    Rest, Spacing, Tuplet,
};

use super::staves::in_force;
use super::Builder;
use crate::failure::{bail, FailureCode};
use crate::num::{dur_value, Q};
use crate::pitch::{pitch_key, to_model, Spelled};
use crate::tables::drum_key;
use crate::types::{Ev, EvId, EvKind, StreamId, Written};

/// The tuplet `bar_items` is filling.
struct OpenTuplet {
    ratio: (i64, i64),
    items: Vec<Item>,
    inner: Q,
    /// The inner length that closes it; `None` for a tuplet [`implied_tuplet`] gives, which
    /// closes once its length is a plain one again.
    target: Option<Q>,
}

/// A timed event's tuplet: its ratio, its length inside the tuplet, and for a written tuplet
/// (`<time-modification>`) the unit it counts (the ratio's first number of them fill it).
type InTuplet = ((i64, i64), Q, Option<Q>);

/// A chord member's identity for the unison check: drum token or spelled pitch.
#[derive(PartialEq)]
enum Ident {
    Drum(&'static str),
    Pitch(Spelled),
}

impl<'d> Builder<'d> {
    /// One stream's items of one measure.
    pub fn bar_items(&mut self, st: StreamId, mi: usize, evs: &[EvId]) -> Vec<Item> {
        let starts = self.streams[st].starts.get(&mi);
        let mut items: Vec<Item> = starts.map_or_else(Vec::new, |s| in_force(s).cloned().collect());
        items.sort_by_key(start_rank);
        let mut open_t: Option<OpenTuplet> = None;
        let mut on = self.streams[st].staff;
        for &e in evs {
            let ev = self.ev(st, e);
            let mut seq: Vec<Item> = Vec::new();
            self.lead(st, &mut on, &ev.pre, &mut seq);
            let graces = ev.graces.clone();
            let kind = ev.kind;
            let dur = ev.dur;
            let (tup_start, tup_stop) = (ev.tup_start, ev.tup_stop);
            // Keep a staff change at the written grace boundary; the sounding beat
            // alone cannot say which grace heads the preceding setting still applies to.
            let mut start = 0;
            for (i, &g) in graces.iter().enumerate() {
                let next = graces.get(i + 1).map(|&n| self.ev(st, n).staff);
                let staff = self.ev(st, g).staff;
                if next != Some(staff) || !self.ev(st, g).after.is_empty() {
                    self.go(st, staff, &mut on, &mut seq);
                    seq.push(self.grace_item(&graces[start..=i], st));
                    seq.extend(self.ev(st, g).after.iter().cloned());
                    start = i + 1;
                }
            }
            self.arrive(st, &mut on, e, &mut seq);
            if kind == EvKind::Skip && dur.is_zero() {
                close(&mut items, &mut open_t);
                items.extend(seq);
                continue;
            }
            let (main, tup) = self.main_items(e, st);
            let Some((tup, inner, unit)) = tup else {
                close(&mut items, &mut open_t);
                items.extend(seq);
                items.extend(main);
                continue;
            };
            if open_t
                .as_ref()
                .is_some_and(|o| o.ratio != tup || (tup_start && o.inner > Q::ZERO))
            {
                close(&mut items, &mut open_t);
            }
            // A change before the first note of a tuplet reads better in front of it.
            if open_t.is_none() && seq.iter().any(|it| matches!(it, Item::Change(_))) {
                items.append(&mut seq);
            }
            let o = open_t.get_or_insert_with(|| OpenTuplet {
                ratio: tup,
                items: Vec::new(),
                inner: Q::ZERO,
                target: unit.map(|u| Q::int(i128::from(tup.0)) * u),
            });
            o.items.extend(seq);
            o.items.extend(main);
            o.inner += inner;
            let full = match o.target {
                Some(target) => o.inner >= target,
                None => is_dyadic(o.inner * Q::new(i128::from(tup.1), i128::from(tup.0))),
            };
            if tup_stop || full {
                close(&mut items, &mut open_t);
            }
        }
        close(&mut items, &mut open_t);
        if let Some(t) = self.streams[st].trailing_of.get(&mi) {
            self.lead(st, &mut on, t, &mut items);
        }
        if mi + 1 == self.n {
            self.lead(st, &mut on, &self.streams[st].trailing, &mut items);
        }
        self.go_home(st, &mut on, &mut items);
        items
    }

    /// How many of [`bar_items`](Self::bar_items) of stream `st` in measure `mi` stand at its
    /// bar line (clef, key, time, pickup, tempo, marks), before its first event.
    pub fn head_len(&self, st: StreamId, mi: usize) -> usize {
        let starts = self.streams[st].starts.get(&mi);
        starts.map_or(0, |s| in_force(s).count())
    }

    /// The item of a group of grace notes.
    fn grace_item(&mut self, graces: &[EvId], st: StreamId) -> Item {
        let kind = if self.ev(st, graces[0]).grace == Some(GraceKind::SlashedGrace) {
            GraceKind::SlashedGrace
        } else {
            GraceKind::Grace
        };
        let mut its = Vec::new();
        for &g in graces {
            let gev = self.ev(st, g);
            let d = match gev.written {
                Some(
                    w @ Written {
                        base: Base::Fraction(_),
                        ..
                    },
                ) => written_dur(w),
                _ => Duration::plain(8),
            };
            its.extend(gev.pre.iter().cloned());
            its.push(self.event_item(g, d, st, None));
        }
        Item::Grace(Grace {
            kind,
            braced: None,
            items: its,
        })
    }

    /// Items of one timed event and the tuplet it belongs to. Strict notation
    /// writes `*n/d` only on `R` and `s`: a note, chord or rest of a length no plain value has
    /// is written in a tuplet ([`implied_tuplet`]), or as a spacer (`duration_scaled`) when
    /// none fits.
    fn main_items(&mut self, ev: EvId, st: StreamId) -> (Vec<Item>, Option<InTuplet>) {
        let e = self.ev(st, ev);
        let (kind, dur, written, tm, measure) = (e.kind, e.dur, e.written, e.tm, e.measure);
        let tm_unit = e.tm_unit;
        if kind == EvKind::Mrest {
            let post = e.post.clone();
            let item = Item::Mrest(Spacing {
                dur: dur_of(dur),
                post: (!post.is_empty()).then_some(post),
            });
            return (vec![item], None);
        }
        let plain = written.filter(|w| matches!(w.base, Base::Fraction(_) | Base::Breve));
        if let (Some((actual, normal)), Some(w)) = (tm, plain) {
            let wv = dur_value(w.base, w.dots);
            if wv * Q::new(i128::from(normal), i128::from(actual)) == dur {
                let item = self.event_item(ev, written_dur(w), st, None);
                let unit = match tm_unit {
                    Some(u) if !u.is_zero() => u,
                    _ => dur_value(w.base, 0),
                };
                return (vec![item], Some(((actual, normal), wv, Some(unit))));
            }
        }
        if let Some(w) = plain {
            if tm.is_none() && dur_value(w.base, w.dots) == dur {
                return (vec![self.event_item(ev, written_dur(w), st, None)], None);
            }
        }
        // Longa and maxima (strict notation writes neither): tied breves.
        if let Some(w) = written.filter(|w| matches!(w.base, Base::Longa | Base::Maxima)) {
            let breves = dur / Q::int(2);
            if tm.is_none() && dur_value(w.base, w.dots) == dur && breves.denom() == 1 {
                let bar = self.bar(measure);
                let name = if w.base == Base::Longa {
                    "long"
                } else {
                    "maxima"
                };
                self.report.add("duration_scaled", bar, Some(name));
                let count = usize::try_from(breves.numer()).expect("a longa holds few breves");
                let breve = Duration {
                    base: Base::Breve,
                    dots: None,
                    scale: None,
                };
                let out = (0..count)
                    .map(|k| self.event_item(ev, breve, st, Some((k, count))))
                    .collect();
                return (out, None);
            }
        }
        if written.is_some() && kind != EvKind::Skip {
            let bar = self.bar(measure);
            self.report.add("duration_adjusted", bar, None);
        }
        if kind == EvKind::Skip {
            return (vec![self.event_item(ev, dur_of(dur), st, None)], None);
        }
        if let Some(d) = value_to_dur(dur) {
            return (vec![self.event_item(ev, d, st, None)], None);
        }
        if let Some(pieces) = split_value(dur) {
            return (self.pieces(ev, st, pieces), None);
        }
        if let Some((ratio, inner, pieces)) = implied_tuplet(dur) {
            return (self.pieces(ev, st, pieces), Some((ratio, inner, None)));
        }
        let bar = self.bar(measure);
        self.report.add("duration_scaled", bar, None);
        let spacer = Item::Skip(Spacing {
            dur: dur_of(dur),
            post: None,
        });
        (vec![spacer], None)
    }

    /// The items of event `ev` written as `pieces`, tied.
    fn pieces(&self, ev: EvId, st: StreamId, pieces: Vec<Duration>) -> Vec<Item> {
        let count = pieces.len();
        pieces
            .into_iter()
            .enumerate()
            .map(|(k, d)| self.event_item(ev, d, st, Some((k, count))))
            .collect()
    }

    /// The item of one event; `piece` = (index, count) of a split duration.
    fn event_item(
        &self,
        ev: EvId,
        dur: Duration,
        st: StreamId,
        piece: Option<(usize, usize)>,
    ) -> Item {
        let ev = self.ev(st, ev);
        let first = piece.is_none_or(|(k, _)| k == 0);
        let last = piece.is_none_or(|(k, n)| k + 1 == n);
        let mut post: Vec<Post> = ev
            .post
            .iter()
            .filter(|p| {
                let closing = is_closing(p);
                (closing && last) || (!closing && first)
            })
            .cloned()
            .collect();
        match ev.kind {
            EvKind::Skip => Item::Skip(Spacing {
                dur,
                post: non_empty(post),
            }),
            EvKind::Rest | EvKind::Mrest => {
                let position = match ev.rest_pos {
                    Some(p) if !self.streams[st].drum => Some(to_model(&p)),
                    _ => None,
                };
                Item::Rest(Rest {
                    dur,
                    position,
                    post: non_empty(post),
                })
            }
            EvKind::Note => {
                let tie_all = ev.heads.iter().all(|h| h.tie_start);
                let tremolo = ev.tremolo.map(tremolo_value);
                if let [h] = ev.heads.as_slice() {
                    let (pitch, drum, accidental) = match h.drum {
                        Some(d) => (None, Some(d.to_string()), None),
                        None => (Some(to_model(&head_pitch(h.pitch))), None, h.accidental),
                    };
                    let mut head_post: Vec<_> = h
                        .post
                        .iter()
                        .filter(|p| if is_closing(p) { last } else { first })
                        .cloned()
                        .collect();
                    head_post.extend(post);
                    let mut post = head_post;
                    if h.tie_start || !last {
                        post.insert(0, Post::Tie { dir: None });
                    }
                    return Item::Note(Note {
                        pitch,
                        drum,
                        accidental,
                        dur,
                        tremolo,
                        post: non_empty(order_post(post)),
                    });
                }
                let mut notes: Vec<(i64, ChordNote)> = Vec::new();
                let mut seen: Vec<Ident> = Vec::new();
                for h in &ev.heads {
                    let ident = match h.drum {
                        Some(d) => Ident::Drum(d),
                        None => Ident::Pitch(head_pitch(h.pitch)),
                    };
                    if seen.contains(&ident) {
                        continue; // a unison doubling in one voice sounds once in LilyPond
                    }
                    seen.push(ident);
                    let (pitch, drum, accidental) = match h.drum {
                        Some(d) => (None, Some(d.to_string()), None),
                        None => (Some(to_model(&head_pitch(h.pitch))), None, h.accidental),
                    };
                    let mut np: Vec<_> = h
                        .post
                        .iter()
                        .filter(|p| if is_closing(p) { last } else { first })
                        .cloned()
                        .collect();
                    if h.tie_start && !tie_all && last {
                        np.insert(0, Post::Tie { dir: None });
                    }
                    let key = match h.drum {
                        Some(d) => drum_key(d).unwrap_or(0),
                        None => pitch_key(&head_pitch(h.pitch)),
                    };
                    let note = ChordNote {
                        pitch,
                        drum,
                        accidental,
                        pre: None,
                        post: non_empty(np),
                    };
                    notes.push((key, note));
                }
                notes.sort_by_key(|(k, _)| *k);
                if tie_all || !last {
                    post.insert(0, Post::Tie { dir: None });
                }
                Item::Chord(Chord {
                    notes: notes.into_iter().map(|(_, n)| n).collect(),
                    dur,
                    tremolo,
                    post: non_empty(order_post(post)),
                })
            }
        }
    }
}

/// Closes the open tuplet into `items`; a ratio the model cannot hold: `bad_file`.
fn close(items: &mut Vec<Item>, open_t: &mut Option<OpenTuplet>) {
    if let Some(o) = open_t.take() {
        items.push(Item::Tuplet(Tuplet {
            ratio: [model_u32(o.ratio.0), model_u32(o.ratio.1)],
            span: None,
            items: o.items,
            post: None,
        }));
    }
}

fn model_u32(v: impl TryInto<u32>) -> NonZeroU32 {
    v.try_into()
        .ok()
        .and_then(NonZeroU32::new)
        .unwrap_or_else(|| bail(FailureCode::BadFile, "a value is outside the score model"))
}

/// A timed note head always carries its pitch (drums aside).
fn head_pitch(p: Option<Spelled>) -> Spelled {
    p.expect("a pitched head")
}

/// `2 ** exponent`, the tremolo the model holds as u32.
fn tremolo_value(exponent: i64) -> u32 {
    u32::try_from(exponent)
        .ok()
        .and_then(|x| 1u32.checked_shl(x))
        .unwrap_or_else(|| bail(FailureCode::BadFile, "a value is outside the score model"))
}

/// `{base, dots}` from `<type>`/`<dot>` as a model duration; too many dots: `bad_file`.
fn written_dur(w: Written) -> Duration {
    let dots =
        match w.dots {
            0 => None,
            n => Some(u8::try_from(n).ok().and_then(Dots::new).unwrap_or_else(|| {
                bail(FailureCode::BadFile, "a value is outside the score model")
            })),
        };
    Duration {
        base: w.base,
        dots,
        scale: None,
    }
}

fn non_empty(post: Vec<Post>) -> Option<Vec<Post>> {
    (!post.is_empty()).then_some(post)
}

/// The value of a post-event, where it is a string.
fn post_value(p: &Post) -> Option<&str> {
    match p {
        Post::Slur { value, .. } | Post::PhrasingSlur { value, .. } => Some(value.text()),
        Post::Beam { value } => Some(value.text()),
        Post::Dynamic { value, .. } | Post::Hairpin { value, .. } => Some(value),
        Post::Fingering {
            value: FingeringValue::Text(t),
            ..
        } => Some(t),
        _ => None,
    }
}

/// The name of a post-event.
fn post_name(p: &Post) -> Option<&str> {
    match p {
        Post::Articulation { name, .. } | Post::Command { name, .. } => Some(name),
        _ => None,
    }
}

/// A post-event that ends something: it goes with the last piece of a split note. A pedal
/// release is not one: it lifts at its moment, the first piece, with a press of a change.
/// A glissando must start on the last piece to reach the next pitch, not its own tie.
fn is_closing(p: &Post) -> bool {
    matches!(post_value(p), Some(")" | "]" | "!"))
        || matches!(post_name(p), Some("laissezVibrer" | "glissando"))
}

/// The rank of a post-event's kind in the printed order.
fn post_rank(p: &Post) -> u8 {
    match p {
        Post::Tie { .. } => 0,
        Post::Beam { .. } => 1,
        Post::Slur { .. } => 2,
        Post::PhrasingSlur { .. } => 3,
        Post::Dynamic { .. } => 4,
        Post::Hairpin { .. } => 5,
        Post::Articulation { .. } => 6,
        Post::Command { .. } => 7,
        Post::Fingering { .. } => 8,
        // A finger change the reader writes as `\finger "4-5"` keeps its place among digits.
        Post::Verbatim { lily } if ariolos_score::vocab::finger_post(lily).is_some() => 8,
        Post::StringNumber { .. } => 9,
        Post::Text { .. } => 10,
        Post::Markup { .. } => 11,
        Post::Verbatim { .. } => 12,
    }
}

/// Sort rank of an item at one moment: command, clef, key, time, partial, transposition,
/// tempo, the rest.
pub fn start_rank(it: &Item) -> u8 {
    match it {
        Item::Verbatim(v) => {
            if v.kind == "time" {
                3
            } else {
                7
            }
        }
        Item::Command(_) => 0,
        Item::Clef(_) => 1,
        Item::Key(_) => 2,
        Item::Time(_) => 3,
        Item::Partial(_) => 4,
        Item::Transposition(_) => 5,
        Item::Tempo(_) => 6,
        _ => 8,
    }
}

/// Post-events in printed order: by kind, a closing slur or beam before an opening one,
/// then as given; repeats dropped except texts.
pub fn order_post(post: Vec<Post>) -> Vec<Post> {
    let mut keyed: Vec<(usize, Post)> = post.into_iter().enumerate().collect();
    keyed.sort_by_key(|(i, p)| {
        let ends = u8::from(!matches!(post_value(p), Some(")" | "]")));
        (post_rank(p), ends, *i)
    });
    let mut out: Vec<Post> = Vec::new();
    for (_, p) in keyed {
        if !out.contains(&p) || matches!(p, Post::Text { .. }) {
            out.push(p);
        }
    }
    keep_words_apart(out)
}

/// The strict reader takes a command word followed by `_` as one longer word: `\trill_\fermata`
/// reads `\trill_` (LilyPond ends the word there). A post written with `_` therefore goes to
/// the latest place where it follows no word, and one that ends in a word itself not before
/// another such post: `_"lunga"_\fermata\trill`.
fn keep_words_apart(posts: Vec<Post>) -> Vec<Post> {
    let mut out: Vec<(Post, String)> = Vec::new();
    for p in posts {
        let s = ariolos_score::printer::post_text(std::slice::from_ref(&p));
        let fits = |i: usize, out: &[(Post, String)]| {
            let after_word = i > 0 && s.starts_with('_') && ends_in_word(&out[i - 1].1);
            let before_under = i < out.len() && out[i].1.starts_with('_') && ends_in_word(&s);
            !after_word && !before_under
        };
        let at = (0..=out.len())
            .rev()
            .find(|&i| fits(i, &out))
            .unwrap_or(out.len());
        out.insert(at, (p, s));
    }
    out.into_iter().map(|(p, _)| p).collect()
}

/// Whether printed post-events end in a command word (`\trill`, `_\fermata`).
fn ends_in_word(s: &str) -> bool {
    let letters = s.len() - s.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
    letters > 0 && s[..s.len() - letters].ends_with('\\')
}

/// Adds a post-event unless the event has it.
pub fn add_post(ev: &mut Ev, post: Post) {
    if !ev.post.contains(&post) {
        ev.post.push(post);
    }
}

const BASES: [u8; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// Whether `v` is a sum of plain values (its denominator a power of two).
pub(super) fn is_dyadic(v: Q) -> bool {
    let d = v.denom();
    d > 0 && d & (d - 1) == 0
}

/// The tuplet that writes length `v` no sum of plain values has: `b:n` for the odd part `b`
/// of its denominator (3 to 31), `n` the largest power of two below `b` (3:2, 5:4, 7:4, 9:8), as
/// the MIDI import's rhythm notation chooses; with the length inside it and its plain values
/// (tied when it needs more than one). `None` when `b` is beyond 31 or the inner length takes
/// more than [`split_value`] gives.
pub fn implied_tuplet(v: Q) -> Option<((i64, i64), Q, Vec<Duration>)> {
    if v <= Q::ZERO || is_dyadic(v) {
        return None;
    }
    let mut odd = v.denom();
    while odd % 2 == 0 {
        odd /= 2;
    }
    if odd > 31 {
        return None;
    }
    let mut normal = 1;
    while normal * 2 < odd {
        normal *= 2;
    }
    let inner = v * Q::new(odd, normal);
    let pieces = value_to_dur(inner)
        .map(|d| vec![d])
        .or_else(|| split_value(inner))?;
    let ratio = (i64::try_from(odd).ok()?, i64::try_from(normal).ok()?);
    Some((ratio, inner, pieces))
}

/// A plain duration (base 1-128, 0-3 dots) of exactly `v`.
pub fn value_to_dur(v: Q) -> Option<Duration> {
    for base in BASES {
        for dots in 0..4 {
            if dur_value(Base::Fraction(base), dots) == v {
                return Some(Duration {
                    base: Base::Fraction(base),
                    dots: Dots::new(dots as u8),
                    scale: None,
                });
            }
        }
    }
    None
}

/// The duration of `v`: plain, else scaled (`*n` or `1*n/d`); factors beyond u32 bail.
pub fn dur_of(v: Q) -> Duration {
    if let Some(d) = value_to_dur(v) {
        return d;
    }
    let (num, den) = (v.numer(), v.denom());
    let (base, scale) = if den & (den - 1) == 0 && den <= 128 {
        (den as u8, [model_u32(num), NonZeroU32::MIN])
    } else {
        (1, [model_u32(num), model_u32(den)])
    };
    Duration {
        base: Base::Fraction(base),
        dots: None,
        scale: Some(scale),
    }
}

/// Plain durations, largest first, at most 16.
pub fn split_value(v: Q) -> Option<Vec<Duration>> {
    let mut cands: Vec<(Q, Duration)> = Vec::new();
    for base in BASES {
        for dots in 0..3 {
            let d = Duration {
                base: Base::Fraction(base),
                dots: Dots::new(dots as u8),
                scale: None,
            };
            cands.push((dur_value(d.base, dots), d));
        }
    }
    cands.sort_by_key(|c| std::cmp::Reverse(c.0));
    let mut out = Vec::new();
    let mut rest = v;
    while rest > Q::ZERO && out.len() < 16 {
        let (value, d) = cands.iter().find(|(value, _)| *value <= rest)?;
        out.push(*d);
        rest -= *value;
    }
    rest.is_zero().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ariolos_score::model::{BeamSide, Clef, Command, Dir as PostDir, SlurSide, Time};

    fn d(base: u8, dots: u8) -> Duration {
        Duration {
            base: Base::Fraction(base),
            dots: Dots::new(dots),
            scale: None,
        }
    }

    fn scaled(base: u8, n: u32, m: u32) -> Duration {
        Duration {
            base: Base::Fraction(base),
            dots: None,
            scale: Some([NonZeroU32::new(n).unwrap(), NonZeroU32::new(m).unwrap()]),
        }
    }

    #[test]
    fn plain_and_scaled_durations() {
        assert_eq!(value_to_dur(Q::new(3, 8)), Some(d(4, 1)));
        assert_eq!(value_to_dur(Q::new(15, 16)), Some(d(2, 3)));
        assert_eq!(value_to_dur(Q::new(5, 8)), None);
        assert_eq!(value_to_dur(Q::int(2)), None);
        assert_eq!(dur_of(Q::new(1, 4)), d(4, 0));
        // a power-of-two denominator keeps the base, others scale a whole
        assert_eq!(dur_of(Q::new(5, 8)), scaled(8, 5, 1));
        assert_eq!(dur_of(Q::int(3)), scaled(1, 3, 1));
        assert_eq!(dur_of(Q::new(1, 3)), scaled(1, 1, 3));
        assert_eq!(dur_of(Q::new(1, 256)), scaled(1, 1, 256));
    }

    #[test]
    fn split_values_largest_first() {
        assert_eq!(split_value(Q::new(5, 8)), Some(vec![d(2, 0), d(8, 0)]));
        assert_eq!(split_value(Q::new(9, 4)), Some(vec![d(1, 2), d(2, 0)]));
        // thirds have no plain pieces; tiny rests below 1/128 neither
        assert_eq!(split_value(Q::new(1, 3)), None);
        assert_eq!(split_value(Q::new(1, 256)), None);
        // at most 16 pieces: 28 = 16 double-dotted wholes split, 29 does not
        assert_eq!(split_value(Q::int(16)).map(|v| v.len()), Some(10));
        assert_eq!(split_value(Q::int(28)).map(|v| v.len()), Some(16));
        assert_eq!(split_value(Q::int(29)), None);
        assert_eq!(split_value(Q::ZERO), Some(vec![]));
    }

    #[test]
    fn post_order_and_dedup() {
        let slur = |v| Post::Slur {
            value: v,
            dir: None,
        };
        let text = Post::Text {
            text: "a".into(),
            dir: None,
        };
        let stacc = Post::Articulation {
            name: "staccato".into(),
            dir: None,
        };
        let got = order_post(vec![
            text.clone(),
            stacc.clone(),
            slur(SlurSide::Open),
            Post::Beam {
                value: BeamSide::Open,
            },
            slur(SlurSide::Close),
            stacc.clone(),
            text.clone(),
            Post::Tie { dir: None },
        ]);
        assert_eq!(
            got,
            vec![
                Post::Tie { dir: None },
                Post::Beam {
                    value: BeamSide::Open
                },
                slur(SlurSide::Close),
                slur(SlurSide::Open),
                stacc,
                text.clone(),
                text,
            ]
        );
    }

    #[test]
    fn a_post_written_with_an_underscore_follows_no_word() {
        let art = |name: &str, dir| Post::Articulation {
            name: name.into(),
            dir,
        };
        let below = Post::Text {
            text: "lunga".into(),
            dir: Some(PostDir::Down),
        };
        let fermata = art("fermata", Some(PostDir::Down));
        let printed = |v: Vec<Post>| ariolos_score::printer::post_text(&order_post(v));
        assert_eq!(
            printed(vec![art("trill", None), fermata.clone()]),
            "_\\fermata\\trill"
        );
        assert_eq!(
            printed(vec![art("fermata", None), below.clone()]),
            "_\"lunga\"\\fermata"
        );
        assert_eq!(
            printed(vec![art("trill", None), fermata, below]),
            "_\"lunga\"_\\fermata\\trill"
        );
        // Shorthand and a word with `^` stay in place.
        assert_eq!(
            printed(vec![
                art("accent", None),
                art("fermata", Some(PostDir::Down))
            ]),
            "->_\\fermata"
        );
        assert_eq!(
            printed(vec![art("trill", None), art("fermata", Some(PostDir::Up))]),
            "\\trill^\\fermata"
        );
        assert!(ends_in_word("\\trill") && ends_in_word("_\\fermata") && !ends_in_word("-."));
        assert!(!ends_in_word("\\<") && !ends_in_word("-1") && !ends_in_word("_\"x\""));
    }

    #[test]
    fn closing_posts_and_start_ranks() {
        assert!(is_closing(&Post::Hairpin {
            value: "!".into(),
            dir: None
        }));
        // A trill stop is at the target's onset, including a note split at a barline.
        assert!(!is_closing(&Post::Command {
            name: "stopTrillSpan".into(),
            dir: None
        }));
        // a pedal release lifts at its moment, the first piece, as a press does
        for name in ["sustainOff", "sustainOn"] {
            assert!(!is_closing(&Post::Command {
                name: name.into(),
                dir: None
            }));
        }
        assert!(!is_closing(&Post::Beam {
            value: BeamSide::Open
        }));
        let mut items = [
            Item::Time(Time {
                value: "3/4".into(),
            }),
            Item::Clef(Clef {
                value: "bass".into(),
            }),
            Item::Command(Command {
                name: "compressEmptyMeasures".into(),
            }),
        ];
        items.sort_by_key(start_rank);
        assert!(matches!(items[0], Item::Command(_)));
        assert!(matches!(items[1], Item::Clef(_)));
        assert!(matches!(items[2], Item::Time(_)));
    }

    #[test]
    fn tremolo_and_dots_bounds() {
        assert_eq!(tremolo_value(3), 8);
        assert_eq!(tremolo_value(31), 1 << 31);
        let w = Written {
            base: Base::Fraction(4),
            dots: 2,
        };
        assert_eq!(written_dur(w), d(4, 2));
    }
}
