//! Directions, navigation sounds and tempo marks, and the [`Plain`] items of a front end
//! without a document.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use ariolos_score::model::{
    Base, Bpm, Dir as Side, Dots, Duration, Item, Ottava, Post, Tempo, Verbatim,
};
use ariolos_score::printer::quote;

use super::items::is_dyadic;
use super::{add_post, Builder};
use crate::failure::{bail, FailureCode};
use crate::num::{dur_value, Q};
use crate::reader::dynamic_post;
use crate::report::BarLabel;
use crate::tables::{spelled_hairpin, type_base};
use crate::text::{clean_text, int_or, parse_fraction, strip_space};
use crate::types::{Dir, Ev, EvId, EvKind, PartId, Plain, StreamId};
use crate::unicode::decimal_value;
use crate::xml::{El, ElId};

/// `seen` keys: `("mark" | "segno" | "coda", gpos)`.
pub type SeenKey = (&'static str, Q);

/// A metronome mark: beat unit (base, dots) and the rounded per-minute value, which reaches
/// the model only when the tempo is printed.
type Metro = (Base, usize, f64);

const DIRECTIONS: &[&str] = &[
    "other-direction",
    "image",
    "principal-voice",
    "accordion-registration",
    "harp-pedals",
    "damp",
    "damp-all",
    "eyeglasses",
    "string-mute",
    "scordatura",
    "percussion",
    "staff-divide",
    "symbol",
];

impl<'d> Builder<'d> {
    pub fn apply_directions(&mut self) {
        let glob = 0;
        let mut seen = HashSet::new();
        for p in 0..self.parts.len() {
            // A crescendo word with dashes, open until their stop: (number, stream)
            let mut dashes: Vec<(String, StreamId)> = Vec::new();
            for mi in 0..self.parts[p].measures.len() {
                let dirs = self.parts[p].measures[mi].dirs.clone();
                for d in &dirs {
                    self.direction(p, d, mi, glob, &mut seen, &mut dashes);
                }
                let sounds = self.parts[p].measures[mi].sounds.clone();
                for (pos, el) in sounds {
                    let tempo = parse_fraction(self.xml().el(el).get("tempo"));
                    if let Some(qpm) = tempo.filter(|q| !q.is_zero()) {
                        let gpos = self.starts[mi] + pos;
                        let own = self.stream_for(p, 1, "");
                        self.tempo(own, gpos, None, Some(qpm), None);
                    }
                    self.nav_sound(el, mi);
                }
                // a segno or coda a barline draws (MusicXML allows both there): at its bar line
                let barlines = self.parts[p].measures[mi].barlines.clone();
                for (side, el) in barlines {
                    let gpos = match side.as_str() {
                        "left" => self.starts[mi],
                        "right" => self.starts[mi] + self.lengths[mi],
                        _ => continue,
                    };
                    let bl = self.xml().el(el);
                    let signs = ["segno", "coda"].map(|name| {
                        let count = bl.children().filter(|c| c.tag() == name).count();
                        (name, u32::try_from(count).unwrap_or(u32::MAX))
                    });
                    for (name, count) in signs {
                        if count > 0 {
                            self.signs.push((gpos, name, count));
                        }
                    }
                }
                let plain = self.parts[p].measures[mi].plain.clone();
                for (pos, item) in plain {
                    let gpos = self.starts[mi] + pos;
                    self.plain(p, gpos, item, glob, &mut seen);
                }
            }
        }
        self.place_tempos();
    }

    /// A [`Plain`] item at `gpos`: a tempo with its own unit, a mark or words, placed as the
    /// matching `<direction>` content is.
    fn plain(
        &mut self,
        p: PartId,
        gpos: Q,
        item: Plain,
        glob: StreamId,
        seen: &mut HashSet<SeenKey>,
    ) {
        match item {
            Plain::Tempo {
                unit: (value, dots),
                per_minute,
                text,
            } => {
                let metro = (unit_base(value), usize::from(dots), f64::from(per_minute));
                let metro = self.breve_unit(metro, self.measure_at(gpos));
                let own = self.stream_for(p, 1, "");
                self.tempo(own, gpos, text, None, Some(metro));
            }
            Plain::Mark(text) => self.mark(glob, gpos, &text, seen),
            Plain::Words { staff, text } => {
                if !text.is_empty() {
                    let st = self.stream_for(p, staff, "");
                    let (ev, _) = self.event_at(st, gpos);
                    let post = self.words_post(text, None, gpos);
                    self.add_post_to(st, ev, post);
                }
            }
        }
    }

    /// Reports the first navigation attribute of a `<sound>`.
    fn nav_sound(&mut self, el: ElId, mi: usize) {
        let el = self.xml().el(el);
        for a in ["dacapo", "dalsegno", "tocoda", "fine", "segno", "coda"] {
            if el.get(a).is_some_and(|v| !v.is_empty()) {
                let bar = self.bar(mi);
                self.report.add("navigation", bar, Some(a));
                return;
            }
        }
    }

    /// One `<direction>`.
    fn direction(
        &mut self,
        p: PartId,
        d: &Dir,
        mi: usize,
        glob: StreamId,
        seen: &mut HashSet<SeenKey>,
        dashes: &mut Vec<(String, StreamId)>,
    ) {
        let doc = self.xml();
        let gpos = self.starts[mi] + d.pos;
        let st = self.stream_for(p, d.staff, &d.voice);
        let del = doc.el(d.el);
        let snd = del.find("sound");
        let tempo = snd.and_then(|s| parse_fraction(s.get("tempo")));
        if let Some(s) = snd {
            self.nav_sound(s.id(), mi);
        }
        let mut words: Vec<String> = Vec::new();
        let mut metronome: Option<El<'d>> = None;
        // the numbers of the dashes this direction starts
        let mut dashes_start: Vec<String> = Vec::new();
        // the segno and coda signs this direction draws
        let mut signs = [0u32; 2];
        for dt in del.findall("direction-type") {
            for ch in dt.children() {
                let t = ch.tag();
                match t {
                    "words" => {
                        let w = clean_text(ch.text().unwrap_or(""), 120);
                        if !w.is_empty() {
                            words.push(w);
                        }
                    }
                    "metronome" => metronome = Some(ch),
                    "dynamics" => {
                        for dynamic in ch.children() {
                            let bar = BarLabel::Label(self.labels[mi].clone());
                            if let Some(post) = dynamic_post(dynamic, &mut self.report, bar) {
                                let (ev, _) = self.event_at(st, gpos);
                                self.add_post_to(st, ev, post);
                            }
                        }
                    }
                    "wedge" => {
                        let val = match ch.get("type") {
                            Some("crescendo") => "<",
                            Some("diminuendo") => ">",
                            Some("stop") => "!",
                            _ => continue,
                        };
                        let (mut ev, i) = self.event_at(st, gpos);
                        let n = self.streams[st].events.len();
                        if val == "!" && self.ev(st, ev).gpos < gpos && i + 1 < n {
                            ev = self.streams[st].events[i + 1];
                        }
                        let post = Post::Hairpin {
                            value: val.to_string(),
                            dir: None,
                        };
                        self.add_post_to(st, ev, post);
                    }
                    "rehearsal" => {
                        let txt = clean_text(ch.text().unwrap_or(""), 20);
                        self.mark(glob, gpos, &txt, seen);
                    }
                    // written between the bar references of the first assembly
                    // ([`Builder::bar_signs`]), as many as the direction draws
                    "segno" => signs[0] += 1,
                    "coda" => signs[1] += 1,
                    // a drum staff has no octave sign (`meaning.notation`)
                    "octave-shift" if self.streams[st].drum => {}
                    "octave-shift" => {
                        let size = int_or(ch.get("size"), 8);
                        let n = if size == 15 { 2 } else { 1 };
                        let value = match ch.get("type") {
                            Some("down") => n,
                            Some("up") => -n,
                            Some("stop") => 0,
                            _ => continue,
                        };
                        let item = Item::Ottava(Ottava { value });
                        match d.after_grace {
                            Some(g) if !self.visits(p, g) => {
                                self.parts[p].events[g].after.push(item);
                            }
                            _ => {
                                let st = self.stream_on(p, d.staff, &d.voice);
                                self.insert_before(st, gpos, item);
                            }
                        }
                    }
                    "pedal" => {
                        let names: &[&str] = match ch.get("type") {
                            Some("start") => &["sustainOn"],
                            Some("stop") => &["sustainOff"],
                            Some("change") => &["sustainOff", "sustainOn"],
                            // strict notation writes the sustain pedal only
                            Some(other @ ("sostenuto" | "discontinue" | "resume")) => {
                                let bar = self.bar(mi);
                                self.report.add("direction", bar, Some(other));
                                &[]
                            }
                            _ => &[],
                        };
                        if !names.is_empty() {
                            let (pst, ev) = self.pedal_event(p, st, gpos);
                            for nm in names {
                                let post = Post::Command {
                                    name: nm.to_string(),
                                    dir: None,
                                };
                                self.add_post_to(pst, ev, post);
                            }
                        }
                    }
                    "dashes" | "bracket" => {
                        let number = ch.get("number").unwrap_or("1").to_string();
                        match ch.get("type") {
                            Some("start") => {
                                let bar = self.bar(mi);
                                self.report.add("text_spanner", bar, None);
                                if t == "dashes" {
                                    dashes_start.push(number);
                                }
                            }
                            // the end of a crescendo word's dashes ends its `\cresc`
                            Some("stop") if t == "dashes" => {
                                if let Some(i) = dashes.iter().position(|(n, _)| *n == number) {
                                    let (_, from) = dashes.remove(i);
                                    self.end_text_span(from, gpos);
                                }
                            }
                            _ => {}
                        }
                    }
                    _ if DIRECTIONS.contains(&t) => {
                        let bar = self.bar(mi);
                        self.report.add("direction", bar, Some(t));
                    }
                    _ => {
                        let bar = self.bar(mi);
                        self.report
                            .add("other", bar, Some(format!("direction/{t}").as_str()));
                    }
                }
            }
        }
        for (name, count) in ["segno", "coda"].into_iter().zip(signs) {
            if count > 0 {
                self.signs.push((gpos, name, count));
            }
        }
        let qpm = tempo.filter(|q| !q.is_zero());
        if metronome.is_some() || qpm.is_some() {
            let mut metro: Option<Metro> = None;
            if let Some(m) = metronome {
                let bu = strip_space(m.findtext("beat-unit").unwrap_or(""));
                let pm = first_number(m.findtext("per-minute").unwrap_or(""));
                match (type_base(bu), pm) {
                    (Some(base), Some(pm)) => {
                        let dots = m.findall("beat-unit-dot").count();
                        let bpm: f64 = pm.parse().expect("digits and one point");
                        let bpm = bpm.round_ties_even();
                        if !bpm.is_finite() {
                            // an infinite tempo
                            bail(FailureCode::BadFile, "a metronome mark is out of range");
                        }
                        metro = Some(self.breve_unit((base, dots, bpm), mi));
                    }
                    _ => {
                        if m.find("beat-unit").is_some() {
                            let bar = self.bar(mi);
                            self.report.add("metronome", bar, None);
                        }
                    }
                }
            }
            let text = if words.first().is_some_and(|w| w.chars().count() <= 40) {
                Some(words.remove(0))
            } else {
                None
            };
            self.tempo(st, gpos, text, qpm, metro);
        }
        for w in words {
            let (ev, _) = self.event_at(st, gpos);
            let dir = match d.placement.as_str() {
                "above" => Some(Side::Up),
                "below" => Some(Side::Down),
                _ => None,
            };
            let post = self.words_post(w, dir, gpos);
            if matches!(post, Post::Hairpin { .. }) {
                for number in dashes_start.drain(..) {
                    dashes.retain(|(n, _)| *n != number);
                    dashes.push((number, st));
                }
            }
            self.add_post_to(st, ev, post);
        }
    }

    /// The post of words at `gpos`: a crescendo or diminuendo word (`cresc.`, `dim.`, which
    /// strict notation writes only as a command, `text.cresc`) becomes `\cresc`, `\dim` or
    /// `\decresc`, which prints the word with dashes to its end and takes no side (reported
    /// as `text_spanner`); any other words stay text.
    fn words_post(&mut self, text: String, dir: Option<Side>, gpos: Q) -> Post {
        match spelled_hairpin(&text) {
            Some(command) => {
                let bar = self.bar(self.measure_at(gpos));
                self.report.add("text_spanner", bar, Some(text.trim()));
                Post::Hairpin {
                    value: command.to_string(),
                    dir: None,
                }
            }
            None => Post::Text { text, dir },
        }
    }

    /// Ends the `\cresc` of stream `st` at `gpos` with `\!` (as a wedge stop ends a hairpin),
    /// unless a dynamic or another hairpin mark stands there already.
    fn end_text_span(&mut self, st: StreamId, gpos: Q) {
        let (mut ev, i) = self.event_at(st, gpos);
        let n = self.streams[st].events.len();
        if self.ev(st, ev).gpos < gpos && i + 1 < n {
            ev = self.streams[st].events[i + 1];
        }
        let marked = self
            .ev(st, ev)
            .post
            .iter()
            .any(|x| matches!(x, Post::Dynamic { .. } | Post::Hairpin { .. }));
        if !marked {
            let post = Post::Hairpin {
                value: "!".to_string(),
                dir: None,
            };
            self.add_post_to(st, ev, post);
        }
    }

    /// The event a pedal mark at `gpos` goes on: one of its own stream starting there, else one
    /// of another stream of part `p` starting there (a piano has one pedal; `pedals` pairs
    /// them per part), else its own stream's event at `gpos`.
    fn pedal_event(&mut self, p: PartId, st: StreamId, gpos: Q) -> (StreamId, EvId) {
        let starting = |b: &Self, s: StreamId| {
            b.streams[s]
                .events
                .iter()
                .copied()
                .find(|&e| b.ev(s, e).gpos == gpos)
        };
        if let Some(e) = starting(self, st) {
            return (st, e);
        }
        let others: Vec<StreamId> = self.parts[p]
            .staff_streams
            .values()
            .flatten()
            .copied()
            .collect();
        if let Some((o, e)) = others
            .into_iter()
            .find_map(|o| starting(self, o).map(|e| (o, e)))
        {
            return (o, e);
        }
        (st, self.event_at(st, gpos).0)
    }

    /// The measure holding `gpos`.
    fn measure_at(&self, gpos: Q) -> usize {
        self.starts
            .partition_point(|&s| s <= gpos)
            .saturating_sub(1)
    }

    /// A `\tempo` item at `gpos`, kept for [`Builder::place_tempos`] with `own`,
    /// the stream of the part that gives it. A second tempo at that moment (another part's, or
    /// a `<sound>` beside a `<direction>`) adds what the first lacks, a text or a speed, and its
    /// metronome mark where the first's speed came from a `<sound>` alone; one with another
    /// text or speed than the first is dropped and reported (`other`, `tempo`).
    fn tempo(
        &mut self,
        own: StreamId,
        gpos: Q,
        text: Option<String>,
        qpm: Option<Q>,
        metro: Option<Metro>,
    ) {
        let mut item = Tempo {
            text: text.filter(|t| !t.is_empty()),
            text_lily: None,
            unit: None,
            bpm: None,
        };
        if let Some((base, dots, bpm)) = metro {
            item.unit = Some(Duration {
                base,
                dots: dots_of(dots),
                scale: None,
            });
            item.bpm = Some(bpm_of(bpm));
        } else if let Some(q) = qpm.filter(|q| !q.is_zero()) {
            item.unit = Some(Duration::plain(4));
            item.bpm = Some(bpm_of(q.to_f64().round_ties_even()));
        }
        if item.text.is_none() && item.unit.is_none() {
            return;
        }
        let printed = metro.is_some();
        let bar = self.bar(self.measure_at(gpos));
        match self.tempos.entry(gpos) {
            Entry::Vacant(v) => {
                v.insert((item, own, printed));
            }
            Entry::Occupied(mut o) => {
                let (first, _, first_printed) = o.get_mut();
                let texts = matches!((&first.text, &item.text), (Some(a), Some(b)) if a != b);
                let speeds = matches!((speed(first), speed(&item)), (Some(a), Some(b)) if a != b);
                if texts || speeds {
                    self.report.add("other", bar, Some("tempo"));
                    return;
                }
                if first.text.is_none() {
                    first.text = item.text;
                }
                if item.unit.is_some() && (first.unit.is_none() || printed && !*first_printed) {
                    first.unit = item.unit;
                    first.bpm = item.bpm;
                    *first_printed = printed;
                }
            }
        }
    }

    /// Writes the tempos [`Builder::tempo`] kept: each at its moment where strict notation can
    /// write one there ([`Builder::tempo_stream`]), else at the nearest moment that can hold
    /// it and holds no other tempo (the later one of two as near), reported as `other`,
    /// `tempo`. A tempo with no such moment, as one after the last note, which nothing
    /// follows for it to act on, is dropped and reported the same way.
    fn place_tempos(&mut self) {
        let tempos = std::mem::take(&mut self.tempos);
        let mut taken: BTreeSet<Q> = BTreeSet::new();
        let mut apart = Vec::new();
        for (gpos, (item, own, _)) in tempos {
            match self.tempo_stream(gpos, own) {
                Some(st) => {
                    self.insert_before(st, gpos, Item::Tempo(item));
                    taken.insert(gpos);
                }
                None => apart.push((gpos, item, own)),
            }
        }
        if apart.is_empty() {
            return;
        }
        let moments = self.tempo_moments();
        for (gpos, item, own) in apart {
            let bar = self.bar(self.measure_at(gpos));
            self.report.add("other", bar, Some("tempo"));
            if gpos >= self.end {
                continue;
            }
            // a bar line always holds one, so neither search leaves the bar
            let i = moments.partition_point(|&m| m < gpos);
            let before = moments[..i]
                .iter()
                .rev()
                .copied()
                .find(|&m| self.tempo_stream(m, own).is_some());
            let after = moments[i..]
                .iter()
                .copied()
                .find(|&m| self.tempo_stream(m, own).is_some());
            let nearer_before = match (before, after) {
                (Some(b), Some(a)) => gpos - b < a - gpos,
                (b, _) => b.is_some(),
            };
            let order = if nearer_before {
                [before, after]
            } else {
                [after, before]
            };
            let free = order.into_iter().flatten().find(|at| !taken.contains(at));
            if let Some(at) = free {
                let st = self
                    .tempo_stream(at, own)
                    .expect("a moment found above holds a tempo");
                self.insert_before(st, at, Item::Tempo(item));
                taken.insert(at);
            }
        }
    }

    /// The stream a tempo at `gpos` is written in: at a bar line the first stream, whose
    /// assembly head holds it; inside a bar the first stream, the part's own
    /// (`own`) or another, in score order, with an event starting at `gpos` (a tempo inside a
    /// bar follows a note of its voice), not one inside a tuplet that opens the bar, where the
    /// tempo would stand before the bar's first note is complete (`bar.placement`). `None` at
    /// or after the end of the music, or where no stream has such an event.
    fn tempo_stream(&mut self, gpos: Q, own: StreamId) -> Option<StreamId> {
        if gpos >= self.end {
            return None;
        }
        if self.starts[self.measure_at(gpos)] == gpos {
            return Some(0);
        }
        let mut order = [0, own].into_iter().chain(0..self.streams.len());
        order.find(|&st| self.tempo_fits(st, gpos))
    }

    /// Whether stream `st` has an event starting at `gpos` inside a bar that a tempo can stand
    /// before ([`Builder::tempo_stream`]).
    fn tempo_fits(&mut self, st: StreamId, gpos: Q) -> bool {
        let Some(e) = self.event_from(st, gpos) else {
            return false;
        };
        let ev = self.ev(st, e);
        if ev.gpos != gpos || ev.dur.is_zero() {
            return false;
        }
        if !in_tuplet(ev) {
            return true;
        }
        let bar_start = self.starts[ev.measure];
        self.event_from(st, bar_start)
            .is_none_or(|first| !in_tuplet(self.ev(st, first)))
    }

    /// The moments a tempo might stand at, in order: the bar lines and the onsets of the
    /// streams' events ([`Builder::tempo_stream`] says which can hold one).
    fn tempo_moments(&mut self) -> Vec<Q> {
        let mut moments: BTreeSet<Q> = self.starts.iter().copied().collect();
        for st in 0..self.streams.len() {
            moments.extend(self.index(st).iter().copied());
        }
        moments.into_iter().collect()
    }

    /// A metronome mark on a longa or maxima, which strict notation does not write as a tempo
    /// unit: the same speed on a breve (a longa is two breves), reported as `metronome`.
    fn breve_unit(&mut self, metro: Metro, mi: usize) -> Metro {
        let (base, dots, bpm) = metro;
        let factor = match base {
            Base::Longa => 2.0,
            Base::Maxima => 4.0,
            _ => return metro,
        };
        let bar = self.bar(mi);
        let detail = if base == Base::Longa {
            "long"
        } else {
            "maxima"
        };
        self.report.add("metronome", bar, Some(detail));
        (Base::Breve, dots, bpm * factor)
    }

    /// A rehearsal mark at the bar line of `gpos` once, as a section label (strict notation
    /// writes `\mark` only as `\mark \default`); an empty text is none. A second, other
    /// mark at that bar line is dropped and reported (`direction`, `rehearsal`).
    fn mark(&mut self, glob: StreamId, gpos: Q, text: &str, seen: &mut HashSet<SeenKey>) {
        let at = self.bar_line_at(gpos);
        if text.is_empty() {
            return;
        }
        if !seen.insert(("mark", at)) {
            if self.marks_at.get(&at).is_some_and(|t| t != text) {
                let bar = self.bar(self.measure_at(at));
                self.report.add("direction", bar, Some("rehearsal"));
            }
            return;
        }
        self.marks_at.insert(at, text.to_string());
        let item = Item::Verbatim(Verbatim {
            kind: "section_label".to_string(),
            lily: format!("\\sectionLabel {}", quote(text)),
        });
        self.insert_before(glob, at, item);
    }

    /// The segno and coda signs by the bar whose reference they stand before in the first
    /// stream's assembly (`n`: after the last bar): strict notation writes them only between
    /// bar references, a segno before a reference, at the start of its bar,
    /// a coda after one, at the end of its bar. A sign inside a bar marks its bar:
    /// a segno its start, a coda its end. As many signs as the direction draws, up to two
    /// (`\segnoMark 2` draws two; more are reported, `direction`); one of each name per bar
    /// line, the first written. A segno at the end of the piece or a coda at its start marks
    /// nothing (the gate's `mark:edge`): it goes, with a report line.
    pub fn bar_signs(&mut self) -> BTreeMap<usize, Vec<Item>> {
        let mut out: BTreeMap<usize, Vec<Item>> = BTreeMap::new();
        let mut seen = HashSet::new();
        for (gpos, name, count) in std::mem::take(&mut self.signs) {
            if self.n == 0 {
                break;
            }
            let at = self.bar_line_at(gpos);
            // the bar starting at `at` (`n` at the end); a coda inside a bar stands after it
            let mut k = self.starts.partition_point(|&s| s < at);
            if name == "coda" && gpos != at {
                k += 1;
            }
            if name == "segno" && k >= self.n || name == "coda" && k == 0 {
                let bar = if k == 0 { 0 } else { self.n - 1 };
                self.report.add("direction", self.bar(bar), Some(name));
                continue;
            }
            if count > 2 {
                let bar = self.bar(k.min(self.n - 1));
                self.report.add("direction", bar, Some(name));
            }
            if seen.insert((name, k)) {
                out.entry(k).or_default().push(Item::Verbatim(Verbatim {
                    kind: name.to_string(),
                    lily: format!("\\{name}Mark {}", count.min(2)),
                }));
            }
        }
        out
    }

    /// The bar line a mark at `gpos` stands at: `gpos` itself at a bar line, else the start of
    /// its bar.
    fn bar_line_at(&self, gpos: Q) -> Q {
        let k = self.starts.partition_point(|&s| s <= gpos);
        match k.checked_sub(1) {
            Some(mi) if gpos < self.starts[mi] + self.lengths[mi] => self.starts[mi],
            _ => gpos,
        }
    }

    /// [`add_post`] on an event of the stream's part.
    fn add_post_to(&mut self, st: StreamId, ev: EvId, post: Post) {
        add_post(self.ev_mut(st, ev), post);
    }
}

/// The speed a tempo gives, in whole notes a minute; `None` for a text alone.
fn speed(t: &Tempo) -> Option<Q> {
    let unit = t.unit.as_ref()?;
    let bpm = *t.bpm.as_ref()?.values().first()?;
    let dots = unit.dots.map_or(0, |d| u32::from(d.get()));
    Some(dur_value(unit.base, dots) * Q::int(i128::from(bpm)))
}

/// Whether event `ev` is written inside a tuplet: it has a time modification, or a length no
/// plain value has (`main_items`).
fn in_tuplet(ev: &Ev) -> bool {
    ev.tm.is_some() || ev.kind != EvKind::Skip && !is_dyadic(ev.dur)
}

/// The model base of a [`Plain::Tempo`] unit, an undotted value in whole notes (1/128 to 8).
fn unit_base(value: Q) -> Base {
    let fraction = (value.numer() == 1)
        .then(|| u8::try_from(value.denom()).ok())
        .flatten()
        .filter(|d| d.is_power_of_two());
    if let Some(d) = fraction {
        return Base::Fraction(d);
    }
    match (value.numer(), value.denom()) {
        (2, 1) => Base::Breve,
        (4, 1) => Base::Longa,
        (8, 1) => Base::Maxima,
        _ => bail(
            FailureCode::Internal,
            "a tempo unit is outside the score model",
        ),
    }
}

/// Dots of a model duration; more than the model holds: `bad_file`.
fn dots_of(dots: usize) -> Option<Dots> {
    if dots == 0 {
        return None;
    }
    let d = u8::try_from(dots).ok().and_then(Dots::new);
    Some(d.unwrap_or_else(|| bail(FailureCode::BadFile, "a value is outside the score model")))
}

/// At least 1, for a rounded, finite value; beyond i64: `bad_file`.
fn bpm_of(bpm: f64) -> Bpm {
    // 2^63 is the first float beyond i64
    if bpm >= 9_223_372_036_854_775_808.0 {
        bail(FailureCode::BadFile, "a value is outside the score model");
    }
    Bpm::new(vec![(bpm as i64).max(1)]).expect("one bpm")
}

/// The first decimal number `\d+(?:\.\d+)?` in `s` (any Unicode digits), as ASCII.
fn first_number(s: &str) -> Option<String> {
    let chars: Vec<char> = s.chars().collect();
    let digit = |i: usize| chars.get(i).and_then(|&c| decimal_value(c));
    let start = (0..chars.len()).find(|&i| digit(i).is_some())?;
    let mut out = String::new();
    let mut i = start;
    while let Some(v) = digit(i) {
        out.push(char::from_digit(v, 10).expect("a decimal digit"));
        i += 1;
    }
    if chars.get(i) == Some(&'.') && digit(i + 1).is_some() {
        out.push('.');
        i += 1;
        while let Some(v) = digit(i) {
            out.push(char::from_digit(v, 10).expect("a decimal digit"));
            i += 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metronome_numbers_are_found_like_the_regex() {
        assert_eq!(first_number("q = 120").as_deref(), Some("120"));
        assert_eq!(first_number("ca. 72.5 bpm").as_deref(), Some("72.5"));
        assert_eq!(first_number("72. 5").as_deref(), Some("72"));
        assert_eq!(
            first_number("\u{0661}\u{0662}\u{0660}").as_deref(),
            Some("120")
        );
        assert_eq!(first_number("fast"), None);
        assert_eq!(first_number(""), None);
    }

    #[test]
    fn bpm_is_at_least_one_and_bounded() {
        assert_eq!(bpm_of(0.0).values(), &[1]);
        assert_eq!(bpm_of(-3.0).values(), &[1]);
        assert_eq!(bpm_of(96.0).values(), &[96]);
        assert_eq!(dots_of(0), None);
        assert_eq!(dots_of(2), Dots::new(2));
    }
}
