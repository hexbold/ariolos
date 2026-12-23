//! Spanners: pedals, slurs, beams, ties, glissandi and trills.

use std::collections::HashSet;

use ariolos_score::model::{Base, BeamSide, Item, Post, SlurSide};

use super::{add_post, Builder};
use crate::num::Q;
use crate::pitch::Spelled;
use crate::types::{EvId, EvKind, StreamId, Written};

/// The two slur kinds a stream nests: `\(` holds a `(` inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SlurKind {
    Slur,
    Phrasing,
}

fn slur_post(kind: SlurKind, value: SlurSide) -> Post {
    match kind {
        SlurKind::Slur => Post::Slur { value, dir: None },
        SlurKind::Phrasing => Post::PhrasingSlur { value, dir: None },
    }
}

/// `p["kind"] == kind and p["value"] == "("`.
fn opens(p: &Post, kind: SlurKind) -> bool {
    match (p, kind) {
        (Post::Slur { value, .. }, SlurKind::Slur) => *value == SlurSide::Open,
        (Post::PhrasingSlur { value, .. }, SlurKind::Phrasing) => *value == SlurSide::Open,
        _ => false,
    }
}

/// `list.remove(x)`: drops the first element equal to `x`.
fn remove_first(post: &mut Vec<Post>, x: &Post) {
    if let Some(i) = post.iter().position(|p| p == x) {
        post.remove(i);
    }
}

const BEAM_OPEN: Post = Post::Beam {
    value: BeamSide::Open,
};
const BEAM_CLOSE: Post = Post::Beam {
    value: BeamSide::Close,
};

impl<'d> Builder<'d> {
    pub fn resolve_spanners(&mut self) {
        self.pedals();
        for st in 0..self.streams.len() {
            self.slurs(st);
            self.beams(st);
            self.ties(st);
            let written = self.all_events(st);
            self.glissandi(st, &written);
            self.trills(st, &written);
            let events = self.streams[st].events.clone();
            for (i, &e) in events.iter().enumerate() {
                let next = events.get(i + 1).copied();
                let mut after = self.ev(st, e).after.clone();
                // Strict notation writes one breath mark or caesura after a note, chord or
                // rest (`music.unattached`): none after a spacer (a cue or hidden note) or a
                // whole-bar rest, the first of two.
                let (kind, measure) = (self.ev(st, e).kind, self.ev(st, e).measure);
                let keep = if matches!(kind, EvKind::Skip | EvKind::Mrest) {
                    0
                } else {
                    1
                };
                for dropped in after.drain(keep.min(after.len())..) {
                    if let Item::Command(c) = dropped {
                        let bar = self.bar(measure);
                        self.report.add("articulation", bar, Some(&c.name));
                    }
                }
                if !after.is_empty() {
                    match next {
                        None => self.streams[st].trailing.extend(after),
                        Some(tgt) => {
                            let t = self.ev_mut(st, tgt);
                            if t.measure == measure || t.onset > Q::ZERO {
                                let mut pre = after;
                                pre.append(&mut t.pre);
                                t.pre = pre;
                            } else {
                                let s = &mut self.streams[st];
                                s.trailing_of.entry(measure).or_default().extend(after);
                            }
                        }
                    }
                }
                // a dynamic ends a hairpin anyway; a lone \! next to it only warns
                let ev = self.ev_mut(st, e);
                if ev.post.iter().any(|p| matches!(p, Post::Dynamic { .. })) {
                    ev.post
                        .retain(|p| !matches!(p, Post::Hairpin { value, .. } if value == "!"));
                }
            }
        }
    }

    /// A strict glissando always goes to the very next single pitch in this
    /// voice. Dropping and reporting an unrepresentable XML span avoids silently
    /// changing its target, or producing a score that the strict gate rejects.
    fn glissandi(&mut self, st: StreamId, events: &[EvId]) {
        let single = |e: &crate::types::Ev| {
            e.kind == EvKind::Note && e.heads.len() == 1 && e.heads[0].pitch.is_some()
        };
        for (i, &e) in events.iter().enumerate() {
            let from = self.ev(st, e);
            let Some(start) = from.gliss_start else {
                continue;
            };
            let start = self.xml().el(start);
            let valid = single(from)
                && events.get(i + 1).is_some_and(|&target| {
                    let to = self.ev(st, target);
                    single(to)
                        && to.gliss_stop.is_some_and(|stop| {
                            let stop = self.xml().el(stop);
                            start.tag() == stop.tag()
                                && start.get("number").unwrap_or("1")
                                    == stop.get("number").unwrap_or("1")
                        })
                });
            if !valid {
                let bar = self.bar(from.measure);
                self.ev_mut(st, e)
                    .post
                    .retain(|p| !matches!(p, Post::Command {name, ..} if name == "glissando"));
                self.report.add("other", bar, Some(start.tag()));
            }
        }
    }

    /// A later-note wavy-line stop names that note's onset, not the following note.
    /// A start and stop on the same note with no incoming span is the conventional
    /// single-note trill: its end belongs to the following note (or the piece end).
    /// Grace notes use the same stream order; they are valid endpoints in LilyPond.
    fn trills(&mut self, st: StreamId, events: &[EvId]) {
        let starts = |p: &Post| matches!(p, Post::Command {name, ..} if name == "startTrillSpan");
        let stop = || Post::Command {
            name: "stopTrillSpan".into(),
            dir: None,
        };
        let mut open: Option<EvId> = None;
        let mut pending = None;
        for (i, &e) in events.iter().enumerate() {
            let ev = self.ev(st, e);
            let begins = ev.post.iter().any(starts);
            let ends = ev.trill_stops > 0 || pending == Some(e);
            let note = ev.kind == EvKind::Note;
            // A synthesized stop from the previous single-note trill leaves
            // this note's own stop available for another single-note pair.
            let incoming = u8::from(open.is_some() && pending != Some(e));
            let single = begins && ev.trill_stops > incoming;
            pending = None;
            if ends {
                if let Some(start) = open.take() {
                    if self.ev(st, start).staff != self.ev(st, e).staff {
                        self.simplify_trill(st, start, "wavy-line ends on the other staff");
                    } else if note {
                        add_post(self.ev_mut(st, e), stop());
                    } else {
                        self.simplify_trill(st, start, "wavy-line ends on a rest or spacer");
                    }
                }
            }
            if !begins {
                continue;
            }
            if !note {
                self.ev_mut(st, e).post.retain(|p| !starts(p));
                let bar = self.bar(self.ev(st, e).measure);
                self.report.add(
                    "ornament_simplified",
                    bar,
                    Some("wavy-line starts on a rest or spacer"),
                );
                continue;
            }
            if open.is_some() {
                // Overlapping XML trills cannot be separate spans in one strict Voice.
                add_post(self.ev_mut(st, e), stop());
                let bar = self.bar(self.ev(st, e).measure);
                self.report
                    .add("ornament_simplified", bar, Some("overlapping wavy-lines"));
            }
            open = Some(e);
            if single {
                if let Some(&next) = events.get(i + 1) {
                    if self.ev(st, next).kind == EvKind::Note {
                        pending = Some(next);
                    } else {
                        self.simplify_trill(st, e, "single-note wavy-line before a rest or spacer");
                        open = None;
                    }
                }
            }
        }
    }

    fn simplify_trill(&mut self, st: StreamId, e: EvId, detail: &str) {
        let ev = self.ev_mut(st, e);
        let mut dir = None;
        ev.post.retain(|p| match p {
            Post::Command { name, dir: side } if name == "startTrillSpan" => {
                dir = *side;
                false
            }
            _ => true,
        });
        add_post(
            ev,
            Post::Articulation {
                name: "trill".into(),
                dir,
            },
        );
        let bar = self.bar(self.ev(st, e).measure);
        self.report.add("ornament_simplified", bar, Some(detail));
    }

    /// Drops a tie start the next note of the stream does not stop.
    ///
    /// The source ends that tie elsewhere (another voice) or not at all, but LilyPond would
    /// tie the two notes of the stream, which the source keeps separate. A tie that no note of
    /// the stream can take, because the next event is a rest, another pitch or nothing, is
    /// dropped too and reported (`other`, `tie`): strict notation refuses it (`music.tie`). So
    /// is a tie from a grace note (strict notation ties no grace note). A graphical
    /// let-ring or repeat tie is independent of the sounding ties.
    fn ties(&mut self, st: StreamId) {
        let events = self.streams[st].events.clone();
        for (i, &e) in events.iter().enumerate() {
            // Older MusicXML exports represented an incoming half tie with an orphan
            // stop only. Preserve that notation without inventing a sounding start.
            let incoming: HashSet<i64> = i
                .checked_sub(1)
                .map(|j| self.ev(st, events[j]))
                .filter(|ev| ev.kind == EvKind::Note && ev.staff == self.ev(st, e).staff)
                .into_iter()
                .flat_map(|ev| ev.heads.iter().filter(|h| h.tie_start).map(|h| h.key))
                .collect();
            for h in &mut self.ev_mut(st, e).heads {
                if h.tie_stop
                    && !incoming.contains(&h.key)
                    && !h
                        .post
                        .iter()
                        .any(|p| matches!(p, Post::Command { name, .. } if name == "repeatTie"))
                {
                    h.post.push(Post::Command {
                        name: "repeatTie".into(),
                        dir: None,
                    });
                }
            }
            let graces = self.ev(st, e).graces.clone();
            for g in graces {
                if self.untie(st, g, &HashSet::new(), &HashSet::new()) {
                    let bar = self.bar(self.ev(st, e).measure);
                    self.report.add("other", bar, Some("tie"));
                }
            }
            if self.ev(st, e).kind != EvKind::Note {
                continue;
            }
            let next = events
                .get(i + 1)
                .map(|&n| self.ev(st, n))
                .filter(|n| n.kind == EvKind::Note && n.graces.is_empty())
                .filter(|n| n.staff == self.ev(st, e).staff);
            let keys: HashSet<i64> = next
                .iter()
                .flat_map(|n| n.heads.iter().map(|h| h.key))
                .collect();
            let stops: HashSet<i64> = next
                .iter()
                .flat_map(|n| n.heads.iter().filter(|h| h.tie_stop).map(|h| h.key))
                .collect();
            if self.untie(st, e, &keys, &stops) {
                let bar = self.bar(self.ev(st, e).measure);
                self.report.add("other", bar, Some("tie"));
            }
            if let Some(&n) = events.get(i + 1) {
                self.spell_tie_ends(st, e, n);
            }
        }
    }

    /// The notes of event `n` that the ties of event `e` end on take the spelling of the notes
    /// they start from: strict notation ties equal spellings only (`music.tie`), and a source
    /// may spell a tied note otherwise (F# tied to Gb at an enharmonic key change), as may the
    /// key respelling of [`Builder::one_key`], which goes by bar. Chains follow in order.
    fn spell_tie_ends(&mut self, st: StreamId, e: EvId, n: EvId) {
        let tied: Vec<(i64, Spelled)> = self
            .ev(st, e)
            .heads
            .iter()
            .filter(|h| h.tie_start)
            .filter_map(|h| Some((h.key, h.pitch?)))
            .collect();
        for (key, pitch) in tied {
            for h in &mut self.ev_mut(st, n).heads {
                if h.key == key && h.pitch.is_some() {
                    h.pitch = Some(pitch);
                }
            }
        }
    }

    /// Drops the tie starts of event `e` that the next note (`keys`, with `stops` the keys it
    /// marks as tied to) does not take: ties the next note stops elsewhere, and
    /// ties to no equal pitch; whether one of the last was dropped.
    fn untie(&mut self, st: StreamId, e: EvId, keys: &HashSet<i64>, stops: &HashSet<i64>) -> bool {
        let mut lost = false;
        for h in &mut self.ev_mut(st, e).heads {
            if !h.tie_start {
                continue;
            }
            if keys.contains(&h.key) && !stops.contains(&h.key) {
                h.tie_start = false;
            } else if !keys.contains(&h.key) {
                h.tie_start = false;
                lost = true;
            }
        }
        lost
    }

    /// Matches slur starts and stops.
    fn slurs(&mut self, st: StreamId) {
        // number -> kind, and number -> (event, post), in insertion order
        let mut open: Vec<(String, SlurKind)> = Vec::new();
        let mut starts: Vec<(String, EvId, Post)> = Vec::new();
        let mut kinds_open: HashSet<SlurKind> = HashSet::new();
        for e in self.all_events(st) {
            let ev = self.ev(st, e);
            let measure = ev.measure;
            let stops: Vec<String> = ev
                .slurs
                .iter()
                .filter(|s| !s.start)
                .map(|s| s.number.clone())
                .collect();
            let begins: Vec<String> = ev
                .slurs
                .iter()
                .filter(|s| s.start)
                .map(|s| s.number.clone())
                .collect();
            for num in stops {
                let Some(oi) = open.iter().position(|(n, _)| *n == num) else {
                    continue;
                };
                let (_, kind) = open.remove(oi);
                let si = starts
                    .iter()
                    .position(|(n, ..)| *n == num)
                    .expect("opened with a start");
                let (_, sev, _) = starts.remove(si);
                kinds_open.remove(&kind);
                if sev == e {
                    self.ev_mut(st, e).post.retain(|p| !opens(p, kind));
                    continue;
                }
                self.ev_mut(st, e)
                    .post
                    .push(slur_post(kind, SlurSide::Close));
            }
            for num in begins {
                if open.iter().any(|(n, _)| *n == num) {
                    let bar = self.bar(measure);
                    self.report.add("slur_unmatched", bar, None);
                    continue;
                }
                let kind = if !kinds_open.contains(&SlurKind::Slur) {
                    SlurKind::Slur
                } else if !kinds_open.contains(&SlurKind::Phrasing) {
                    SlurKind::Phrasing
                } else {
                    let bar = self.bar(measure);
                    self.report.add("slur_nested", bar, None);
                    continue;
                };
                let post = slur_post(kind, SlurSide::Open);
                self.ev_mut(st, e).post.push(post.clone());
                open.push((num.clone(), kind));
                kinds_open.insert(kind);
                starts.push((num, e, post));
            }
        }
        for (_, e, post) in starts {
            remove_first(&mut self.ev_mut(st, e).post, &post);
            let bar = self.bar(self.ev(st, e).measure);
            self.report.add("slur_unmatched", bar, None);
        }
    }

    /// The sustain pedal of each part, whichever of its staves and voices writes it (a piano
    /// has one damper pedal; MusicXML pairs a part's pedal marks, a direction's staff only
    /// places them). Strict notation draws a pedal mark under its own staff and pairs a release
    /// with a press of that staff (`music.spanner`), so a release written on another staff than
    /// the press goes to the press's staff, at the same moment where that staff has an event
    /// there, else at its next event (reported as `direction`, `pedal`). A release with no pedal
    /// down is dropped and reported (LilyPond: "cannot find start of piano pedal"), so a change
    /// with none down only presses. One press a moment: a second staff's press at the same
    /// moment repeats it. At one moment a release goes before a press, as LilyPond reads them.
    fn pedals(&mut self) {
        let is = |p: &Post, name: &str| matches!(p, Post::Command { name: n, .. } if n == name);
        for p in 0..self.parts.len() {
            let sts: Vec<StreamId> = self.parts[p]
                .staff_streams
                .values()
                .flatten()
                .copied()
                .collect();
            // (moment, stream, event) of every event with a pedal mark, in time order
            let mut marks: Vec<(Q, StreamId, EvId)> = Vec::new();
            for &st in &sts {
                for &e in &self.streams[st].events {
                    let ev = self.ev(st, e);
                    if ev
                        .post
                        .iter()
                        .any(|x| is(x, "sustainOn") || is(x, "sustainOff"))
                    {
                        marks.push((ev.gpos, st, e));
                    }
                }
            }
            marks.sort_by_key(|m| m.0);
            let moments: Vec<Vec<(Q, StreamId, EvId)>> = marks
                .chunk_by(|a, b| a.0 == b.0)
                .map(<[_]>::to_vec)
                .collect();
            // the staff that holds the pedal down
            let mut down: Option<i64> = None;
            // releases moved to a later event of a press's staff, settled
            let mut placed: HashSet<EvId> = HashSet::new();
            for moment in moments {
                let t = moment[0].0;
                let with = |b: &Builder<'_>, name: &str| -> Vec<(StreamId, EvId)> {
                    moment
                        .iter()
                        .filter(|&&(_, st, e)| b.ev(st, e).post.iter().any(|x| is(x, name)))
                        .map(|&(_, st, e)| (st, e))
                        .collect()
                };
                let mut releases = with(self, "sustainOff");
                releases.retain(|(_, e)| !placed.contains(e));
                let presses = with(self, "sustainOn");
                if !releases.is_empty() {
                    let on_staff = releases
                        .iter()
                        .any(|&(st, e)| Some(self.ev(st, e).staff) == down);
                    for &(st, e) in &releases {
                        if Some(self.ev(st, e).staff) != down {
                            self.ev_mut(st, e).post.retain(|x| !is(x, "sustainOff"));
                        }
                    }
                    let bar = self.bar(self.ev(moment[0].1, moment[0].2).measure);
                    match (down, on_staff) {
                        (None, _) => self.report.add("direction", bar, Some("pedal")),
                        (Some(d), false) => {
                            match self.release_on_staff(p, d, t) {
                                Some((e, true)) => {
                                    placed.insert(e);
                                }
                                Some((e, false)) => {
                                    placed.insert(e);
                                    self.report.add("direction", bar, Some("pedal"));
                                }
                                None => self.report.add("direction", bar, Some("pedal")),
                            }
                        }
                        (Some(_), true) => {}
                    }
                }
                if presses.is_empty() {
                    if !releases.is_empty() {
                        down = None;
                    }
                    continue;
                }
                let staves: Vec<i64> = presses
                    .iter()
                    .map(|&(st, e)| self.ev(st, e).staff)
                    .collect();
                let k = staves.iter().position(|&s| Some(s) == down).unwrap_or(0);
                for (i, &(st, e)) in presses.iter().enumerate() {
                    if staves[i] != staves[k] {
                        self.ev_mut(st, e).post.retain(|x| !is(x, "sustainOn"));
                    }
                }
                down = Some(staves[k]);
            }
        }
    }

    /// Writes a pedal release on staff `staff` of part `p` at `t`: on an event of that staff
    /// starting there, before its press; else on the next event of the staff. The event, and
    /// whether it stands at `t`; `None` when the staff has no event from `t` on.
    fn release_on_staff(&mut self, p: usize, staff: i64, t: Q) -> Option<(EvId, bool)> {
        // the staff's own streams first
        let mut sts: Vec<StreamId> = self.parts[p]
            .staff_streams
            .values()
            .flatten()
            .copied()
            .collect();
        sts.sort_by_key(|&st| self.streams[st].staff != staff);
        let mut best: Option<(Q, StreamId, EvId)> = None;
        for st in sts {
            for &e in &self.streams[st].events {
                let ev = self.ev(st, e);
                let at = ev.gpos;
                if ev.staff == staff && at >= t && best.is_none_or(|b| at < b.0) {
                    best = Some((at, st, e));
                }
            }
        }
        let (at, st, e) = best?;
        let off = Post::Command {
            name: "sustainOff".to_string(),
            dir: None,
        };
        let post = &mut self.ev_mut(st, e).post;
        if !post.contains(&off) {
            let press = post
                .iter()
                .position(|x| matches!(x, Post::Command { name, .. } if name == "sustainOn"));
            post.insert(press.unwrap_or(post.len()), off);
        }
        Some((e, at == t))
    }

    /// Each event preceded by its grace notes.
    fn all_events(&self, st: StreamId) -> Vec<EvId> {
        let mut out = Vec::new();
        for &e in &self.streams[st].events {
            out.extend(self.ev(st, e).graces.iter().copied());
            out.push(e);
        }
        out
    }

    /// Beams as strict notation writes a manual beam (`music.beam`): over notes of an
    /// eighth or shorter, in one bar, with no rest, spacer or longer note inside. A source beam
    /// is cut at each of them and at the bar line, and every run of two notes or more keeps a
    /// beam of its own (`beam_cut`, the bar where the source beam ends); a beam that never
    /// ends, or a note without beam inside one, drops the run it is in.
    fn beams(&mut self, st: StreamId) {
        // the notes of the open source beam since its last cut, and whether it was cut
        let mut run: Vec<EvId> = Vec::new();
        let mut open = false;
        let mut cut = false;
        let events = self.streams[st].events.clone();
        for e in events {
            let ev = self.ev(st, e);
            let (measure, beam) = (ev.measure, ev.beam.clone());
            let beamable = ev.kind == EvKind::Note
                && matches!(ev.written, Some(Written { base: Base::Fraction(b), .. }) if b >= 8);
            let other_bar = run
                .first()
                .is_some_and(|&f| self.ev(st, f).measure != measure);
            if open && (!beamable || other_bar) {
                self.beam_run(st, &mut run);
                cut = true;
            }
            if !beamable {
                continue;
            }
            match beam.as_deref() {
                Some("begin") => {
                    run = vec![e];
                    open = true;
                    cut = false;
                }
                Some("end") if open => {
                    run.push(e);
                    self.beam_run(st, &mut run);
                    if cut {
                        let bar = self.bar(measure);
                        self.report.add("beam_cut", bar, None);
                    }
                    open = false;
                }
                None | Some("") => {
                    run.clear();
                    open = false;
                }
                _ if open => run.push(e),
                _ => {}
            }
        }
    }

    /// Writes the beam run `run` of [`beams`](Self::beams), two notes or more, and empties it.
    fn beam_run(&mut self, st: StreamId, run: &mut Vec<EvId>) {
        if let [first, .., last] = run.as_slice() {
            let (first, last) = (*first, *last);
            self.ev_mut(st, first).post.insert(0, BEAM_OPEN);
            self.ev_mut(st, last).post.insert(0, BEAM_CLOSE);
        }
        run.clear();
    }
}
