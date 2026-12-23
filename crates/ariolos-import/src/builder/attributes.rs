//! Time signatures, keys and clefs at sounding pitch: keys transposed by the transposition in
//! effect and spelled within seven sharps or flats, again at a change of transposition,
//! concert keys for transposing parts of a MIDI import, octave clefs for octave-down
//! transposition, no `\transposition`.

use std::cmp::Reverse;
use std::collections::HashMap;

use ariolos_score::model::{Alter, Clef, Item, Key, Partial, Pitch, Step, Time, Verbatim};

use super::{dur_of, Builder};
use crate::num::{dur_value, Q};
use crate::pitch::{fifths_pitch, moves_key, sounding_fifths, transpose_pitch};
use crate::report::Report;
use crate::tables::mode_fifths;
use crate::types::{Attr, AttrValue, ClefAnchor, EvKind, PartId, StreamId, TimeSig};

/// (sign, line) -> clef name.
const CLEFS: &[((&str, i64), &str)] = &[
    (("G", 2), "treble"),
    (("G", 1), "french"),
    (("F", 4), "bass"),
    (("F", 3), "varbaritone"),
    (("F", 5), "subbass"),
    (("C", 1), "soprano"),
    (("C", 2), "mezzosoprano"),
    (("C", 3), "alto"),
    (("C", 4), "tenor"),
    (("C", 5), "baritone"),
];

/// LilyPond's clef when a staff states none.
const DEFAULT_CLEF: &str = "treble";

/// Every clef the importer writes: the clefs of [`CLEFS`], the octave clefs of the treble and
/// bass clef, and `percussion` (strict notation has no other octave clef, `clef.unknown`).
pub const WRITTEN_CLEFS: &[&str] = &[
    "alto",
    "baritone",
    "bass",
    "bass^8",
    "bass_8",
    "french",
    "mezzosoprano",
    "percussion",
    "soprano",
    "subbass",
    "tenor",
    "treble",
    "treble^8",
    "treble_8",
    "varbaritone",
];

impl<'d> Builder<'d> {
    /// Time signatures and pickup in every stream; keys and clefs on each staff's primary
    /// stream. No `\compressEmptyMeasures` for a multi-bar rest: strict notation writes no
    /// layout commands.
    pub fn apply_attributes(&mut self) {
        // time signatures and pickup in every stream (a voice line states its own meter)
        let mut prev: Option<TimeSig> = None;
        for mi in 0..self.n {
            let e = self.eff[mi].clone();
            if prev.as_ref() != Some(&e) {
                for st in 0..self.streams.len() {
                    let item = time_item(&e, &mut self.report, &self.labels[mi]);
                    self.streams[st].starts.entry(mi).or_default().push(item);
                }
            }
            prev = Some(e);
            if mi == 0 && self.pickup {
                for st in 0..self.streams.len() {
                    let item = Item::Partial(Partial {
                        dur: dur_of(self.lengths[0]),
                    });
                    self.streams[st].starts.entry(0).or_default().push(item);
                }
            }
        }
        // MuseScore's MIDI import writes unreliable written keys for transposing parts
        self.concert_keys = if self.source_label == "MIDI" {
            self.midi_concert_keys()
        } else {
            None
        };
        for p in 0..self.parts.len() {
            let percussion = self.parts[p].percussion;
            // staff -> (fifths of the tonic, mode): the key item's identity
            let mut last_key: HashMap<i64, (i128, String)> = HashMap::new();
            // staff -> the written key in effect (fifths, mode)
            let mut written: HashMap<i64, (i64, String)> = HashMap::new();
            let mut last_clef: HashMap<i64, String> = HashMap::new();
            // staff -> the clef the source gives, before the octave rule
            let mut source_clef: HashMap<i64, String> = HashMap::new();
            let mut last_tr: Option<(i64, i64)> = None;
            for mi in 0..self.parts[p].measures.len() {
                let attrs = self.parts[p].measures[mi].attrs.clone();
                for (i, a) in attrs.iter().cloned().enumerate() {
                    let gpos = self.starts[mi] + a.pos;
                    match a.value {
                        AttrValue::Key { fifths, mode } if !percussion => {
                            // One key a part, as strict notation has one key at a time
                            // (`key.differs`): a key written for one staff is the part's; a
                            // different key of another staff at the same position is
                            // dropped and reported.
                            let earlier = attrs[..i].iter().find_map(|b| match &b.value {
                                AttrValue::Key { fifths: f, mode: m } if b.pos == a.pos => {
                                    Some((*f, m.clone()))
                                }
                                _ => None,
                            });
                            if let Some(first) = earlier {
                                if first != (fifths, mode.clone()) {
                                    let bar = self.bar(mi);
                                    self.report.add("other", bar, Some("key"));
                                }
                                continue;
                            }
                            // the transposition of the music after this key
                            let tr = effective_transpose(&attrs, i);
                            let staves: Vec<i64> = (1..=self.parts[p].staves).collect();
                            for s in staves {
                                written.insert(s, (fifths, mode.clone()));
                                let at = (gpos, mi, a.pos);
                                self.key(p, s, (fifths, &mode), tr, at, &mut last_key);
                            }
                        }
                        AttrValue::Clef {
                            sign,
                            line,
                            octave_change,
                        } => {
                            if percussion {
                                continue;
                            }
                            let staff = a.staff.unwrap_or(1);
                            let Some(source) = clef_name(&sign, line, octave_change) else {
                                let bar = self.bar(mi);
                                self.report.add("clef", bar, Some(sign.as_str()));
                                continue;
                            };
                            let name = nearest_clef(&source).to_string();
                            if name != source {
                                let bar = self.bar(mi);
                                self.report.add("clef", bar, Some(source.as_str()));
                            }
                            source_clef.insert(staff, name.clone());
                            let name = octave_clef(name, effective_transpose(&attrs, i));
                            let md = &self.parts[p].measures[mi];
                            let anchor = md.clef_anchors.get(&i).copied();
                            // A backup may put an earlier change in a later XML
                            // voice, even within one beat of grace notes. Keep
                            // explicit changes and let the engraver deduplicate
                            // in musical order, including the next header.
                            let parallel = self.parts[p]
                                .staff_streams
                                .get(&staff)
                                .is_some_and(|streams| streams.len() > 1);
                            if anchor.is_some() && parallel {
                                last_clef.remove(&staff);
                            } else if last_clef.insert(staff, name.clone()).as_ref() == Some(&name)
                            {
                                continue;
                            }
                            let item = Item::Clef(Clef { value: name });
                            match anchor {
                                Some(ClefAnchor::AfterGrace(g)) if !self.visits(p, g) => {
                                    self.parts[p].events[g].after.push(item);
                                    continue;
                                }
                                Some(ClefAnchor::Before(index)) => {
                                    let next =
                                        md.events.get(index).map(|&id| &self.parts[p].events[id]);
                                    if let Some(e) =
                                        next.filter(|e| e.staff == staff && e.onset == a.pos)
                                    {
                                        let st = self.stream_on(p, staff, &e.voice);
                                        self.insert_before(st, gpos, item);
                                        continue;
                                    }
                                }
                                _ => {}
                            }
                            self.place(p, staff, gpos, mi, a.pos, item);
                        }
                        // a change of transposition re-applies the octave rule to each
                        // staff's source clef, unless a clef at the same position follows; an
                        // unchanged clef (LilyPond's treble where none was printed yet) is not
                        // repeated.
                        AttrValue::Transpose {
                            diatonic,
                            chromatic,
                        } if !percussion => {
                            let tr = Some((diatonic, chromatic));
                            if tr == last_tr {
                                continue;
                            }
                            last_tr = tr;
                            // each staff's written key sounds anew, unless a key of the
                            // staff follows at the same position
                            for s in 1..=self.parts[p].staves {
                                if key_follows(&attrs, i, s) {
                                    continue;
                                }
                                if let Some((fifths, mode)) = written.get(&s).cloned() {
                                    let at = (gpos, mi, a.pos);
                                    self.key(p, s, (fifths, &mode), tr, at, &mut last_key);
                                }
                            }
                            for s in 1..=self.parts[p].staves {
                                if clef_follows(&attrs, i, s) {
                                    continue;
                                }
                                let src = source_clef.get(&s).map_or(DEFAULT_CLEF, String::as_str);
                                let name = octave_clef(src.to_string(), tr);
                                let shown = last_clef.get(&s).map_or(DEFAULT_CLEF, String::as_str);
                                if name == shown {
                                    continue;
                                }
                                last_clef.insert(s, name.clone());
                                self.place(p, s, gpos, mi, a.pos, Item::Clef(Clef { value: name }));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        self.one_key();
    }

    /// One key at a time for the whole score: strict notation writes the same `\key` in every
    /// pitched assembly (`key.differs`), and the bars hold sounding pitch for every part,
    /// so the concert key serves them all. Of the key lines the parts write, the score
    /// takes the one that leaves the fewest notes outside its key ([`outside_key`]), so that
    /// parts written without a signature (horns, trumpets), with none at all or with rests
    /// only cannot give the music a key it is not in; of lines as good, the one more parts
    /// write, then more parts whose transposition does not move the key (their written key is
    /// the concert key), then the earliest part's. Only parts with notes vote; a timpani
    /// part that writes no key signature votes neither and keeps none (strict notation allows
    /// a timpani staff without `\key`). A part that writes other keys (a horn
    /// without a key signature, a part with none, another mode) keeps its pitches, takes these
    /// keys and is reported (`other`, `key`) at the bars where its key changes; where its key
    /// is the enharmonic twin of the score's (Gb major for F# major), its notes are spelled in
    /// the score's key.
    fn one_key(&mut self) {
        let pitched: Vec<PartId> = (0..self.parts.len())
            .filter(|&p| !self.parts[p].percussion)
            .collect();
        let lines: Vec<Vec<(usize, Key)>> = pitched.iter().map(|&p| self.key_line(p)).collect();
        let bare_timpani: Vec<bool> = pitched
            .iter()
            .zip(&lines)
            .map(|(&p, line)| {
                self.parts[p].instrument == "timpani"
                    && normal_keys(line).iter().all(|(_, k)| signature(k) == 0)
            })
            .collect();
        let notes: Vec<bool> = pitched.iter().map(|&p| self.has_notes(p)).collect();
        // the parts writing each line: (first part's index, parts, parts in concert pitch)
        let mut groups: HashMap<String, (usize, usize, usize)> = HashMap::new();
        let mut group_of = Vec::with_capacity(lines.len());
        let voters = (0..lines.len()).any(|i| notes[i] && !bare_timpani[i]);
        for (i, line) in lines.iter().enumerate() {
            let id = format!("{:?}", normal_keys(line));
            group_of.push(id.clone());
            if bare_timpani[i] || voters && !notes[i] {
                continue;
            }
            let concert = usize::from(!self.moves_keys(pitched[i]));
            let g = groups.entry(id).or_insert((i, 0, 0));
            g.1 += 1;
            g.2 += concert;
        }
        let best = groups
            .values()
            .map(|&(first, parts, concert)| {
                let cost = self.outside_key(&pitched, &normal_keys(&lines[first]));
                (cost, Reverse(parts), Reverse(concert), first)
            })
            .min();
        let Some((.., best)) = best else {
            return;
        };
        for (i, &p) in pitched.iter().enumerate() {
            if group_of[i] == group_of[best] {
                continue;
            }
            if bare_timpani[i] {
                self.drop_keys(p);
            } else {
                self.take_keys(p, &lines[i], &lines[best]);
            }
        }
    }

    /// Whether part `p` has a pitched note.
    fn has_notes(&self, p: PartId) -> bool {
        let pd = &self.parts[p];
        pd.events
            .iter()
            .any(|e| e.kind == EvKind::Note && e.heads.iter().any(|h| h.pitch.is_some()))
    }

    /// How many notes of the parts `pitched` fall outside the key of their bar in the key line
    /// `score`: their pitch class is none of the seven its signature has, whatever their
    /// spelling.
    fn outside_key(&self, pitched: &[PartId], score: &[(usize, Key)]) -> usize {
        // per bar, the pitch classes of its signature: the fifths from the one before it to
        // the fifth after its last sharp (F C G D A E B for none)
        let mut scale: Vec<[bool; 12]> = vec![[false; 12]; self.n];
        for (k, (mi, key)) in score.iter().enumerate() {
            let until = score.get(k + 1).map_or(self.n, |next| next.0);
            let fifths = signature(key);
            let mut set = [false; 12];
            for f in fifths - 1..=fifths + 5 {
                set[(7 * f).rem_euclid(12) as usize] = true;
            }
            for bar in scale.iter_mut().take(until).skip(*mi) {
                *bar = set;
            }
        }
        let mut out = 0;
        for &p in pitched {
            for e in &self.parts[p].events {
                let Some(set) = scale.get(e.measure).filter(|_| e.kind == EvKind::Note) else {
                    continue;
                };
                out += e
                    .heads
                    .iter()
                    .filter(|h| h.pitch.is_some() && !set[h.key.rem_euclid(12) as usize])
                    .count();
            }
        }
        out
    }

    /// A timpani part writing no key signature keeps none ([`one_key`]): its `\key` items go,
    /// unreported, as no signature changes.
    ///
    /// [`one_key`]: Builder::one_key
    fn drop_keys(&mut self, p: PartId) {
        let streams: Vec<StreamId> = self.parts[p]
            .staff_streams
            .values()
            .flatten()
            .copied()
            .collect();
        for st in streams {
            for items in self.streams[st].starts.values_mut() {
                items.retain(|x| !matches!(x, Item::Key(_)));
            }
        }
    }

    /// Whether a transposition of part `p` moves its key signature.
    fn moves_keys(&self, p: PartId) -> bool {
        self.parts[p]
            .measures
            .iter()
            .flat_map(|md| &md.attrs)
            .any(|a| {
                let own = match a.value {
                    AttrValue::Transpose {
                        diatonic,
                        chromatic,
                    } => Some((diatonic, chromatic)),
                    _ => None,
                };
                moves_key(a.transpose) || moves_key(own)
            })
    }

    /// The keys part `p` writes, by measure (those of its first staff: a part has one key).
    fn key_line(&self, p: PartId) -> Vec<(usize, Key)> {
        let Some(sts) = self.parts[p].staff_streams.values().next() else {
            return Vec::new();
        };
        (0..self.n)
            .filter_map(|mi| {
                sts.iter().find_map(|&st| {
                    let items = self.streams[st].starts.get(&mi)?;
                    items.iter().rev().find_map(|it| match it {
                        Item::Key(k) => Some((mi, k.clone())),
                        _ => None,
                    })
                })
            })
            .collect()
    }

    /// Part `p`, which writes the keys `own`, takes the keys `score` instead ([`one_key`]).
    ///
    /// [`one_key`]: Builder::one_key
    fn take_keys(&mut self, p: PartId, own: &[(usize, Key)], score: &[(usize, Key)]) {
        let (own_n, score_n) = (normal_keys(own), normal_keys(score));
        let (mut a, mut b) = (0, 0);
        for mi in 0..self.n {
            while a + 1 < own_n.len() && own_n[a + 1].0 <= mi {
                a += 1;
            }
            while b + 1 < score_n.len() && score_n[b + 1].0 <= mi {
                b += 1;
            }
            let change = own_n[a].0 == mi || score_n[b].0 == mi;
            if change && own_n[a].1 != score_n[b].1 {
                let bar = self.bar(mi);
                self.report.add("other", bar, Some("key"));
            }
            let (mine, theirs) = (signature(&own_n[a].1), signature(&score_n[b].1));
            // a diminished second: Gb to F# when the score's key has twelve fifths more
            let step = match theirs - mine {
                12 => -1,
                -12 => 1,
                _ => continue,
            };
            let evs = self.parts[p].measures[mi].events.clone();
            for e in evs {
                for head in &mut self.parts[p].events[e].heads {
                    if let Some(pitch) = head.pitch.as_mut() {
                        if let Some(spelled) = transpose_pitch(pitch, step, 0) {
                            *pitch = spelled;
                        }
                    }
                }
            }
        }
        let staves: Vec<(i64, Vec<StreamId>)> = self.parts[p]
            .staff_streams
            .iter()
            .map(|(&s, sts)| (s, sts.clone()))
            .collect();
        for (_, sts) in &staves {
            for &st in sts {
                for items in self.streams[st].starts.values_mut() {
                    items.retain(|x| !matches!(x, Item::Key(_)));
                }
            }
        }
        for (s, _) in &staves {
            for (mi, key) in score {
                let gpos = self.starts[*mi];
                self.place(p, *s, gpos, *mi, Q::ZERO, Item::Key(key.clone()));
            }
        }
    }

    /// The key of staff `s` sounding from the written `(fifths, mode)` under `tr`, placed at
    /// `(gpos, mi, pos)` unless the staff shows it already; a tonic beyond 12 fifths is
    /// `key_nonstandard`.
    fn key(
        &mut self,
        p: PartId,
        s: i64,
        written: (i64, &str),
        tr: Option<(i64, i64)>,
        at: (Q, usize, Q),
        last_key: &mut HashMap<i64, (i128, String)>,
    ) {
        let (gpos, mi, pos) = at;
        let (fifths, mode) = self.sounding_key(written.0, written.1, tr, gpos);
        let tonic = i128::from(fifths)
            + i128::from(mode_fifths(&mode).expect("the reader keeps known modes"));
        let ident = (tonic, mode.clone());
        if last_key.get(&s) == Some(&ident) {
            return;
        }
        last_key.insert(s, ident);
        if tonic.abs() > 12 {
            let bar = self.bar(mi);
            self.report.add("key_nonstandard", bar, None);
            return;
        }
        let (step, alter) = fifths_pitch(tonic as i64);
        let item = Item::Key(Key {
            tonic: Pitch {
                step,
                alter: Alter::from_halves((2 * alter) as i8).expect("a key within 12 fifths"),
                octave: None,
            },
            mode,
        });
        self.place(p, s, gpos, mi, pos, item);
    }

    /// The sounding key signature and mode of the written `(fifths, mode)` under `tr` at
    /// `gpos`: transposed within seven sharps or flats. In a MIDI import a part whose
    /// transposition moves the key takes the concert key in effect there, else its written key
    /// as the concert key.
    pub fn sounding_key(
        &self,
        fifths: i64,
        mode: &str,
        tr: Option<(i64, i64)>,
        gpos: Q,
    ) -> (i64, String) {
        if self.source_label == "MIDI" && moves_key(tr) {
            let concert = self
                .concert_keys
                .as_deref()
                .and_then(|keys| keys.iter().rev().find(|k| k.0 <= gpos));
            return match concert {
                Some((_, f, m)) => (*f, m.clone()),
                None => (fifths, mode.to_string()),
            };
        }
        (sounding_fifths(fifths, tr), mode.to_string())
    }

    /// The keys `(position, fifths, mode)` of staff 1 of the first pitched part that has
    /// keys and no transposition moving them. MuseScore's MIDI import writes the MIDI's key
    /// for such parts; for a transposing part it writes the concert key, or (without a key in
    /// the MIDI) one transposed twice, as the written key.
    fn midi_concert_keys(&self) -> Option<Vec<(Q, i64, String)>> {
        self.parts
            .iter()
            .filter(|pd| !pd.percussion)
            .find_map(|pd| {
                let mut keys = Vec::new();
                for (mi, md) in pd.measures.iter().enumerate() {
                    for (i, a) in md.attrs.iter().enumerate() {
                        let AttrValue::Key { fifths, mode } = &a.value else {
                            continue;
                        };
                        if moves_key(effective_transpose(&md.attrs, i)) {
                            return None;
                        }
                        if matches!(a.staff, None | Some(0 | 1)) {
                            keys.push((self.starts[mi] + a.pos, *fifths, mode.clone()));
                        }
                    }
                }
                (!keys.is_empty()).then_some(keys)
            })
    }

    /// Places an item: at a bar line in the staff's first stream, and in every stream of the staff
    /// where one of them starts the bar with grace notes (the import would not copy it there,
    /// `bar.placement`); inside a bar before the event at `gpos`. A key change inside a bar
    /// goes to the next bar line (strict notation changes the key only there,
    /// `bar.placement`), reported as `other`, `key`; at the last bar's end it goes. The last
    /// key at a bar line counts.
    fn place(&mut self, p: PartId, staff: i64, gpos: Q, mi: usize, pos: Q, item: Item) {
        let Some(sts) = self.parts[p].staff_streams.get(&staff).cloned() else {
            return;
        };
        let (mi, pos) = match item {
            Item::Key(_) if !pos.is_zero() => {
                let bar = self.bar(mi);
                self.report.add("other", bar, Some("key"));
                if mi + 1 >= self.n {
                    return;
                }
                (mi + 1, Q::ZERO)
            }
            _ => (mi, pos),
        };
        if !pos.is_zero() {
            self.insert_before(sts[0], gpos, item);
            return;
        }
        // The initial clef belongs in every assembly head when graces are
        // present. A later header acts once, at the staff's earliest grace.
        // Repeating it on the principal in a second voice can undo a subsequent
        // change at the same beat. Key changes still belong to every assembly.
        if mi > 0 && matches!(item, Item::Clef(_)) {
            let at = self.starts[mi];
            let mut first = sts[0];
            let mut longest = Q::ZERO;
            for &st in &sts {
                let Some(e) = self.event_from(st, at) else {
                    continue;
                };
                let ev = self.ev(st, e);
                if ev.gpos != at {
                    continue;
                }
                let mut len = Q::ZERO;
                for &g in &ev.graces {
                    len += self
                        .ev(st, g)
                        .written
                        .map_or(Q::new(1, 8), |w| dur_value(w.base, w.dots));
                }
                if len > longest {
                    longest = len;
                    first = st;
                }
            }
            self.streams[first].starts.entry(mi).or_default().push(item);
            return;
        }
        let grace = sts.iter().any(|&st| self.starts_with_grace(st, mi));
        let targets = if grace { &sts[..] } else { &sts[..1] };
        for &st in targets {
            let starts = self.streams[st].starts.entry(mi).or_default();
            if matches!(item, Item::Key(_)) {
                starts.retain(|x| !matches!(x, Item::Key(_)));
            }
            starts.push(item.clone());
        }
    }

    /// Whether stream `st` starts measure `mi` with grace notes.
    fn starts_with_grace(&self, st: StreamId, mi: usize) -> bool {
        let s = &self.streams[st];
        s.events
            .iter()
            .map(|&e| &self.parts[s.part].events[e])
            .find(|ev| ev.measure == mi)
            .is_some_and(|ev| !ev.graces.is_empty())
    }
}

/// The attributes after `attrs[i]` at the same position: later `<attributes>` elements read
/// before any note, which take effect together with it.
fn same_position(attrs: &[Attr], i: usize) -> impl Iterator<Item = &Attr> {
    let pos = attrs[i].pos;
    attrs[i + 1..].iter().take_while(move |a| a.pos == pos)
}

/// The transposition of the music after `attrs[i]`. A `<transpose>` of a later
/// `<attributes>` element at the same position applies to the keys and clefs before it (an
/// exporter may write it apart; the notes after both sound by it); otherwise the one in effect
/// after the item's own `<attributes>` element.
pub fn effective_transpose(attrs: &[Attr], i: usize) -> Option<(i64, i64)> {
    same_position(attrs, i)
        .filter_map(|a| match a.value {
            AttrValue::Transpose {
                diatonic,
                chromatic,
            } => Some(Some((diatonic, chromatic))),
            _ => None,
        })
        .last()
        .unwrap_or(attrs[i].transpose)
}

/// Keys by measure as the score holds them: LilyPond's C major from the start when the first
/// is written later or none is.
fn normal_keys(keys: &[(usize, Key)]) -> Vec<(usize, Key)> {
    let mut out = keys.to_vec();
    if out.first().is_none_or(|(mi, _)| *mi != 0) {
        let c = Key {
            tonic: Pitch {
                step: Step::C,
                alter: Alter::from_halves(0).expect("a natural"),
                octave: None,
            },
            mode: "major".to_string(),
        };
        out.insert(0, (0, c));
    }
    out
}

/// The key signature of `key` in fifths (sharps positive).
fn signature(key: &Key) -> i64 {
    let step = match key.tonic.step {
        Step::F => -1,
        Step::C => 0,
        Step::G => 1,
        Step::D => 2,
        Step::A => 3,
        Step::E => 4,
        Step::B => 5,
    };
    let alter = i64::from(key.tonic.alter.halves()) / 2;
    step + 7 * alter - mode_fifths(&key.mode).unwrap_or(0)
}

/// A `<key>` of `staff` (or of every staff) follows `attrs[i]` at the same position (it
/// states the key the transposition at `i` would otherwise re-emit).
fn key_follows(attrs: &[Attr], i: usize, staff: i64) -> bool {
    same_position(attrs, i).any(|a| {
        matches!(a.value, AttrValue::Key { .. })
            && match a.staff {
                None | Some(0) => true,
                Some(s) => s == staff,
            }
    })
}

/// A `<clef>` of `staff` follows `attrs[i]` at the same position (it states the clef the
/// transposition at `i` would otherwise re-emit).
fn clef_follows(attrs: &[Attr], i: usize, staff: i64) -> bool {
    same_position(attrs, i)
        .any(|a| matches!(a.value, AttrValue::Clef { .. }) && a.staff.unwrap_or(1) == staff)
}

/// The item of a time signature.
pub fn time_item(e: &TimeSig, _report: &mut Report, _label: &str) -> Item {
    match &e.spec {
        None => Item::Time(Time {
            value: format!("{}/{}", e.total.numer(), e.total.denom()),
        }),
        Some((nums, den)) if nums.len() > 1 => {
            let sum: i128 = nums.iter().map(|&n| i128::from(n)).sum();
            let list: Vec<String> = nums.iter().map(i64::to_string).collect();
            Item::Verbatim(Verbatim {
                kind: "time".to_string(),
                lily: format!("\\time {} {sum}/{den}", list.join(",")),
            })
        }
        Some((nums, den)) => Item::Time(Time {
            value: format!("{}/{den}", nums[0]),
        }),
    }
}

/// The clef name of a MusicXML clef's sign, line and octave change.
pub fn clef_name(sign: &str, line: Option<i64>, octv: i64) -> Option<String> {
    if sign == "percussion" {
        return Some("percussion".to_string());
    }
    if matches!(sign, "TAB" | "none" | "jianpu") {
        return None;
    }
    let line = line.or(match sign {
        "G" => Some(2),
        "F" => Some(4),
        "C" => Some(3),
        _ => None,
    })?;
    let base = CLEFS.iter().find(|((s, l), _)| *s == sign && *l == line)?.1;
    // LilyPond's names: `_8` an octave down, `^15` two up, `_22` three down
    let suffix = match octv.signum() {
        -1 => "_",
        1 => "^",
        _ => return Some(base.to_string()),
    };
    let interval = i128::from(octv).abs() * 7 + 1;
    Some(format!("{base}{suffix}{interval}"))
}

/// The clef of [`WRITTEN_CLEFS`] nearest to clef `name` of [`clef_name`]: the clef itself
/// when strict notation writes it; else the same clef with the octave mark it has nearest in
/// direction (`treble_15` is `treble_8`, `bass^22` is `bass^8`), or without an octave mark
/// where it has none (`alto_8` is `alto`).
pub fn nearest_clef(name: &str) -> &'static str {
    if let Some(&w) = WRITTEN_CLEFS.iter().find(|&&w| w == name) {
        return w;
    }
    let (base, down) = match name.find(['_', '^']) {
        Some(i) => (&name[..i], name[i..].starts_with('_')),
        None => (name, false),
    };
    let octave = match (base, down) {
        ("treble", true) => "treble_8",
        ("treble", false) => "treble^8",
        ("bass", true) => "bass_8",
        ("bass", false) => "bass^8",
        _ => base,
    };
    WRITTEN_CLEFS
        .iter()
        .find(|&&w| w == octave)
        .copied()
        .unwrap_or(DEFAULT_CLEF)
}

/// `treble`/`bass` become `treble_8`/`bass_8` while the transposition in effect sounds an
/// octave or more lower (chromatic <= -12); every other clef is returned unchanged.
pub fn octave_clef(name: String, transpose: Option<(i64, i64)>) -> String {
    match transpose {
        Some((_, chromatic)) if chromatic <= -12 => match name.as_str() {
            "treble" => "treble_8".to_string(),
            "bass" => "bass_8".to_string(),
            _ => name,
        },
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clef_names_follow_sign_line_and_octave() {
        assert_eq!(clef_name("G", None, 0).as_deref(), Some("treble"));
        assert_eq!(clef_name("G", Some(2), -1).as_deref(), Some("treble_8"));
        assert_eq!(clef_name("F", None, 1).as_deref(), Some("bass^8"));
        assert_eq!(clef_name("C", Some(4), 0).as_deref(), Some("tenor"));
        assert_eq!(clef_name("C", None, 2).as_deref(), Some("alto^15"));
        assert_eq!(
            clef_name("F", Some(3), -2).as_deref(),
            Some("varbaritone_15")
        );
        assert_eq!(clef_name("G", Some(2), 3).as_deref(), Some("treble^22"));
        assert_eq!(
            clef_name("percussion", None, 0).as_deref(),
            Some("percussion")
        );
        assert_eq!(clef_name("TAB", Some(5), 0), None);
        assert_eq!(clef_name("G", Some(3), 0), None);
        assert_eq!(clef_name("X", None, 0), None);
        assert_eq!(clef_name("", None, 0), None);
    }

    #[test]
    fn clefs_strict_notation_does_not_write_become_the_nearest_it_writes() {
        for &w in WRITTEN_CLEFS {
            assert_eq!(nearest_clef(w), w);
        }
        for (name, nearest) in [
            ("treble_15", "treble_8"),
            ("treble^15", "treble^8"),
            ("treble^22", "treble^8"),
            ("bass_15", "bass_8"),
            ("bass^15", "bass^8"),
            ("alto_8", "alto"),
            ("tenor^15", "tenor"),
            ("french_8", "french"),
            ("soprano^8", "soprano"),
            ("varbaritone_15", "varbaritone"),
            ("subbass^8", "subbass"),
        ] {
            assert_eq!(nearest_clef(name), nearest, "{name}");
        }
        // what the reader reads becomes a clef strict notation writes, the octave clefs of the
        // transposing parts included
        for sign in ["G", "F", "C"] {
            for line in 1..=5 {
                for octave in -3..=3 {
                    if let Some(name) = clef_name(sign, Some(line), octave) {
                        let near = nearest_clef(&name);
                        assert!(WRITTEN_CLEFS.contains(&near), "{name}");
                        let shown = octave_clef(near.to_string(), Some((-7, -12)));
                        assert!(WRITTEN_CLEFS.contains(&shown.as_str()), "{shown}");
                    }
                }
            }
        }
    }

    #[test]
    fn octave_down_transposition_gets_an_octave_clef() {
        let down = Some((-7, -12));
        assert_eq!(octave_clef("treble".into(), down), "treble_8");
        assert_eq!(octave_clef("bass".into(), Some((-14, -24))), "bass_8");
        // a clef carrying the octave already stays; other clefs stay
        assert_eq!(octave_clef("bass_8".into(), down), "bass_8");
        assert_eq!(octave_clef("tenor".into(), down), "tenor");
        // less than an octave down, octave up, none
        assert_eq!(octave_clef("treble".into(), Some((-1, -2))), "treble");
        assert_eq!(octave_clef("treble".into(), Some((7, 12))), "treble");
        assert_eq!(octave_clef("bass".into(), None), "bass");
    }

    #[test]
    fn time_items_plain_composite_and_total() {
        let mut r = Report::new();
        let plain = TimeSig {
            total: Q::new(3, 4),
            spec: Some((vec![3], 4)),
            symbol: None,
        };
        assert_eq!(
            time_item(&plain, &mut r, "1"),
            Item::Time(Time {
                value: "3/4".into()
            })
        );
        let composite = TimeSig {
            total: Q::new(7, 8),
            spec: Some((vec![2, 2, 3], 8)),
            symbol: None,
        };
        assert_eq!(
            time_item(&composite, &mut r, "1"),
            Item::Verbatim(Verbatim {
                kind: "time".into(),
                lily: "\\time 2,2,3 7/8".into()
            })
        );
        let total = TimeSig {
            total: Q::new(5, 4),
            spec: None,
            symbol: Some("common".into()),
        };
        assert_eq!(
            time_item(&total, &mut r, "1"),
            Item::Time(Time {
                value: "5/4".into()
            })
        );
        assert!(r.as_list().is_empty());
    }
}
