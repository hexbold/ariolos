//! The reader: the part list and every part's measures (notes and heads, drums, directions,
//! attributes, transposition), always at sounding pitch.

use std::collections::{BTreeMap, HashMap};

use ariolos_score::model::Command;
use ariolos_score::model::{Accidental, Dir as PostDir, FingeringValue, GraceKind, Item, Post};
use ariolos_score::printer::quote;

use crate::failure::{bail, FailureCode, ImportFailure};
use crate::num::{dur_value, Q};
use crate::pitch::{
    diatonic_of, fit_transpose, pitch_key, quarter_part, spell_default, transpose_pitch, Spelled,
};
use crate::report::{BarLabel, Report};
use crate::tables::{
    articulation, drum_key, drum_token, dynamic_nearest, fermata, is_dynamic, is_shortening,
    mode_fifths, nearest_semitone, note_known, ornament, step_of, technical, type_base, Nearest,
};
use crate::text::{
    clean_text, digit_runs, int_or, lowercase, parse_fraction, parse_int, strip_space,
};
use crate::types::{
    Attr, AttrValue, ClefAnchor, Dir, Ev, EvId, EvKind, Group, Head, Lyric, MeasureData, PartData,
    Slur, TimeSig, Written,
};
use crate::xml::{Doc, El, ElId};
use crate::MAX_MEASURES;

fn too_large() -> ! {
    bail(FailureCode::TooLarge, "a number in the file is too large")
}

fn ck(v: Option<i64>) -> i64 {
    v.unwrap_or_else(|| too_large())
}

/// A `\d+` run as an integer; beyond i64: `too_large`.
fn run_int(run: &str) -> i64 {
    run.parse::<i64>().unwrap_or_else(|_| too_large())
}

fn bar(mi: usize) -> Option<BarLabel> {
    Some(BarLabel::Index(mi))
}

/// The text of the first `tag` child without surrounding whitespace; `""` without one.
fn findtext_stripped<'d>(el: El<'d>, tag: &str) -> &'d str {
    strip_space(el.findtext(tag).unwrap_or(""))
}

/// The written key signature (fifths) in effect per staff while a part is read: a
/// `<key>` without `number` sets every staff.
#[derive(Debug, Default)]
struct WrittenKeys {
    all: Option<i64>,
    by_staff: HashMap<i64, i64>,
}

impl WrittenKeys {
    fn set(&mut self, staff: Option<i64>, fifths: i64) {
        match staff {
            Some(s) if s != 0 => {
                self.by_staff.insert(s, fifths);
            }
            _ => {
                self.all = Some(fifths);
                self.by_staff.clear();
            }
        }
    }

    fn get(&self, staff: i64) -> Option<i64> {
        self.by_staff.get(&staff).copied().or(self.all)
    }
}

pub struct Reader<'d> {
    pub doc: &'d Doc,
    pub root: ElId,
    pub report: Report,
    /// Part id -> catalogue name (`instruments=`).
    pub overrides: BTreeMap<String, String>,
    pub groups: Vec<Group>,
    /// The written keys of the part being read.
    keys: WrittenKeys,
}

impl<'d> Reader<'d> {
    pub fn new(doc: &'d Doc, overrides: BTreeMap<String, String>) -> Reader<'d> {
        Reader {
            doc,
            root: doc.root(),
            report: Report::new(),
            overrides,
            groups: Vec::new(),
            keys: WrittenKeys::default(),
        }
    }

    /// `read_part_list`: part id -> part, and the ids in order. No `<part-list>`: `bad_file`;
    /// a `score-part` without id or a repeated id: `bad_file`.
    pub fn read_part_list(
        &mut self,
    ) -> Result<(HashMap<String, PartData>, Vec<String>), ImportFailure> {
        let Some(pl) = self.doc.el(self.root).find("part-list") else {
            return Err(ImportFailure::new(FailureCode::BadFile, "no part list"));
        };
        let mut infos: HashMap<String, PartData> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        // number -> (symbol, list position of its first part); a group's parts are the ones
        // listed from its start to its stop, so it holds a range, not their ids
        let mut open_groups: HashMap<&str, (String, usize)> = HashMap::new();
        for el in pl.children() {
            match el.tag() {
                "score-part" => {
                    let Some(pid) = el.get("id") else {
                        return Err(ImportFailure::new(
                            FailureCode::BadFile,
                            "a part without id",
                        ));
                    };
                    if infos.contains_key(pid) {
                        return Err(ImportFailure::new(
                            FailureCode::BadFile,
                            "two parts with the same id",
                        ));
                    }
                    let mut pd = PartData::new(pid.to_string());
                    pd.name = clean_text(el.findtext("part-name").unwrap_or(""), 60);
                    pd.abbrev = clean_text(el.findtext("part-abbreviation").unwrap_or(""), 30);
                    for si in el.findall("score-instrument") {
                        if let Some(snd) = si.findtext("instrument-sound") {
                            if !snd.is_empty() && pd.sound.is_empty() {
                                pd.sound = strip_space(snd).to_string();
                            }
                        }
                    }
                    for mi in el.findall("midi-instrument") {
                        let prog = parse_int(mi.findtext("midi-program"));
                        let unp = parse_int(mi.findtext("midi-unpitched"));
                        // midi-unpitched marks percussion; channel 10 alone does not (exporters
                        // hand out channels in part order, so a tenth pitched part lands on it)
                        if let Some(unp) = unp {
                            let key = ck(unp.checked_sub(1));
                            pd.unpitched_keys.insert(mi.get("id"), key);
                            pd.percussion = true;
                        }
                        if let Some(prog) = prog {
                            if pd.program.is_none() && (1..=128).contains(&prog) {
                                pd.program = Some((prog - 1) as u8);
                            }
                        }
                    }
                    pd.listed = order.len();
                    infos.insert(pid.to_string(), pd);
                    order.push(pid.to_string());
                }
                "part-group" => {
                    let num = el.get("number").unwrap_or("1");
                    match el.get("type") {
                        Some("start") => {
                            let symbol = findtext_stripped(el, "group-symbol").to_string();
                            open_groups.insert(num, (symbol, order.len()));
                        }
                        Some("stop") => {
                            if let Some((symbol, first)) = open_groups.remove(num) {
                                if first < order.len()
                                    && matches!(symbol.as_str(), "bracket" | "square" | "brace")
                                {
                                    self.groups.push(Group {
                                        symbol,
                                        listed: first..order.len(),
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Ok((infos, order))
    }

    /// `read_part`: the measures of one part; more than `MAX_MEASURES`: `too_large`.
    pub fn read_part(&mut self, pd: &mut PartData, part_el: ElId) -> Result<(), ImportFailure> {
        let mut divisions: i64 = 1;
        let mut cur_transpose: Option<(i64, i64)> = None;
        self.keys = WrittenKeys::default();
        for (mi, meas) in self.doc.el(part_el).findall("measure").enumerate() {
            let number = match meas.get("number") {
                Some(n) => n.to_string(),
                None => (mi + 1).to_string(),
            };
            let mut md = MeasureData::new(number);
            md.implicit = meas.get("implicit") == Some("yes");
            let mut pos = Q::ZERO;
            let mut maxpos = Q::ZERO;
            // last timed/grace note event (chord attach)
            let mut last: Option<EvId> = None;
            let mut last_grace: Option<EvId> = None;
            for el in meas.children() {
                match el.tag() {
                    "attributes" => {
                        let first = md.attrs.len();
                        (divisions, cur_transpose) =
                            self.attributes(el, pd, &mut md, pos, divisions, cur_transpose, mi);
                        if let Some(g) = last_grace {
                            for (i, a) in md.attrs.iter().enumerate().skip(first) {
                                if matches!(a.value, AttrValue::Clef { .. })
                                    && a.staff.unwrap_or(1) == pd.events[g].staff
                                {
                                    md.clef_anchors.insert(i, ClefAnchor::AfterGrace(g));
                                }
                            }
                        }
                    }
                    "note" => {
                        let ev = self.note(el, pd, mi, pos, divisions, last, cur_transpose);
                        if let Some(id) = ev {
                            if ev != last {
                                let e = &pd.events[id];
                                if e.grace.is_none() {
                                    pos = e.onset + e.dur;
                                }
                                md.events.push(id);
                            }
                            last = ev;
                            last_grace = pd.events[id].grace.is_some().then_some(id);
                        }
                    }
                    "backup" => {
                        last_grace = None;
                        pos -= self.dur(el, divisions);
                        if pos < Q::ZERO {
                            pos = Q::ZERO;
                        }
                    }
                    "forward" => {
                        last_grace = None;
                        pos += self.dur(el, divisions);
                    }
                    "direction" => {
                        let mut off = Q::ZERO;
                        if let Some(o) = el.find("offset") {
                            if o.get("sound") == Some("yes") {
                                off = parse_fraction(o.text()).unwrap_or(Q::ZERO)
                                    / (Q::int(i128::from(divisions)) * Q::int(4));
                            }
                        }
                        let staff = int_or(el.findtext("staff"), 1);
                        let voice = findtext_stripped(el, "voice");
                        md.dirs.push(Dir {
                            pos: (pos + off).max(Q::ZERO),
                            staff,
                            voice: voice.to_string(),
                            placement: el.get("placement").unwrap_or("").to_string(),
                            el: el.id(),
                            measure: mi,
                            after_grace: last_grace.filter(|&g| {
                                let e = &pd.events[g];
                                off.is_zero()
                                    && e.staff == staff
                                    && (voice.is_empty() || e.voice == voice)
                            }),
                        });
                    }
                    // strict notation has no chord names (`\new ChordNames`): chord symbols
                    // are not imported, one report line says so.
                    "harmony" => self.report.add("chord_symbols", bar(mi), None),
                    "barline" => {
                        let loc = el.get("location").unwrap_or("right");
                        if loc == "left" || loc == "right" {
                            md.barlines.push((loc.to_string(), el.id()));
                        } else {
                            self.report.add("barline_middle", bar(mi), None);
                        }
                    }
                    "sound" => md.sounds.push((pos, el.id())),
                    "figured-bass" => self.report.add("figured_bass", bar(mi), None),
                    "print" | "bookmark" | "link" | "grouping" => {}
                    tag => self.report.add("other", bar(mi), Some(tag)),
                }
                if pos > maxpos {
                    maxpos = pos;
                }
            }
            md.length = maxpos;
            pd.measures.push(md);
            if pd.measures.len() > MAX_MEASURES {
                return Err(ImportFailure::new(
                    FailureCode::TooLarge,
                    "too many measures",
                ));
            }
        }
        Ok(())
    }

    /// `<duration>` in whole notes (0 when missing or negative).
    fn dur(&self, el: El<'d>, divisions: i64) -> Q {
        match parse_fraction(el.findtext("duration")) {
            Some(v) if v >= Q::ZERO => v / (Q::int(i128::from(divisions)) * Q::int(4)),
            _ => Q::ZERO,
        }
    }

    /// Divisions, staves, keys, times, clefs, transposition, measure styles,
    /// staff details. Returns the new divisions and transposition in effect.
    #[allow(clippy::too_many_arguments)]
    fn attributes(
        &mut self,
        el: El<'d>,
        pd: &mut PartData,
        md: &mut MeasureData,
        pos: Q,
        divisions: i64,
        cur_transpose: Option<(i64, i64)>,
        mi: usize,
    ) -> (i64, Option<(i64, i64)>) {
        let mut divisions = divisions;
        let mut cur_transpose = cur_transpose;
        let first_attr = md.attrs.len();
        let push = |md: &mut MeasureData, staff: Option<i64>, value: AttrValue| {
            md.attrs.push(Attr {
                pos,
                staff,
                value,
                transpose: None,
            });
        };
        if let Some(d) = parse_int(el.findtext("divisions")) {
            if d > 0 {
                divisions = d;
            }
        }
        if let Some(st) = parse_int(el.findtext("staves")) {
            if st != 0 && st > pd.staves {
                pd.staves = st.min(8);
            }
        }
        for k in el.findall("key") {
            let staff = parse_int(k.get("number"));
            let Some(fifths) = parse_int(k.findtext("fifths")) else {
                self.report.add("key_nonstandard", bar(mi), None);
                continue;
            };
            let mode_text = match k.findtext("mode") {
                Some("") | None => "major",
                Some(m) => m,
            };
            let mut mode = lowercase(strip_space(mode_text));
            if mode_fifths(&mode).is_none() {
                if mode != "none" {
                    self.report.add("key_mode", bar(mi), Some(&mode));
                }
                mode = "major".to_string();
            }
            self.keys.set(staff, fifths);
            push(md, staff, AttrValue::Key { fifths, mode });
        }
        for t in el.findall("time") {
            if t.find("senza-misura").is_some() {
                self.report.add("senza_misura", bar(mi), None);
                continue;
            }
            let beats: Vec<&str> = t.findall("beats").map(|b| b.text().unwrap_or("")).collect();
            let types: Vec<Option<i64>> = t
                .findall("beat-type")
                .map(|b| parse_int(b.text()))
                .collect();
            let symbol = t.get("symbol").map(str::to_string);
            if beats.len() != 1 || types.first().is_none_or(Option::is_none) {
                self.report.add("time_composite", bar(mi), None);
                let mut total = Q::ZERO;
                for (b, bt) in beats.iter().zip(&types) {
                    // `bt or 4`
                    let den = match bt {
                        Some(0) | None => 4,
                        Some(v) => *v,
                    };
                    for part in digit_runs(b) {
                        let n = part.parse::<i128>().unwrap_or_else(|_| too_large());
                        total += Q::new(n, i128::from(den));
                    }
                }
                if total > Q::ZERO {
                    push(
                        md,
                        None,
                        AttrValue::Time(TimeSig {
                            total,
                            spec: None,
                            symbol,
                        }),
                    );
                }
                continue;
            }
            let nums: Vec<i64> = digit_runs(beats[0]).iter().map(|x| run_int(x)).collect();
            if nums.is_empty() {
                continue;
            }
            let den = types[0].unwrap_or(4);
            let sum: i128 = nums
                .iter()
                .try_fold(0i128, |a, &n| a.checked_add(i128::from(n)))
                .unwrap_or_else(|| too_large());
            push(
                md,
                None,
                AttrValue::Time(TimeSig {
                    total: Q::new(sum, i128::from(den)),
                    spec: Some((nums, den)),
                    symbol,
                }),
            );
        }
        for c in el.findall("clef") {
            let staff = int_or(c.get("number"), 1);
            let sign = findtext_stripped(c, "sign").to_string();
            let line = parse_int(c.findtext("line"));
            let octave_change = int_or(c.findtext("clef-octave-change"), 0);
            if !pos.is_zero() || c.get("after-barline") == Some("yes") || !md.events.is_empty() {
                md.clef_anchors
                    .insert(md.attrs.len(), ClefAnchor::Before(md.events.len()));
            }
            push(
                md,
                Some(staff),
                AttrValue::Clef {
                    sign,
                    line,
                    octave_change,
                },
            );
        }
        if let Some(tr) = el.find("transpose") {
            let chrom = int_or(tr.findtext("chromatic"), 0);
            // only <chromatic> is required; a missing <diatonic> follows from it
            let dia = match tr.find("diatonic") {
                Some(d) => int_or(d.text(), 0),
                None => diatonic_of(chrom),
            };
            let mut octc = int_or(tr.findtext("octave-change"), 0);
            if tr.find("double").is_some() {
                octc = ck(octc.checked_sub(1));
            }
            let diatonic = ck(octc.checked_mul(7).and_then(|o| dia.checked_add(o)));
            let chromatic = ck(octc.checked_mul(12).and_then(|o| chrom.checked_add(o)));
            cur_transpose = Some((diatonic, chromatic));
            push(
                md,
                None,
                AttrValue::Transpose {
                    diatonic,
                    chromatic,
                },
            );
        }
        // every entry of this element carries the transposition in
        // effect after it, so keys before a <transpose> in the same element use it too.
        for a in &mut md.attrs[first_attr..] {
            a.transpose = cur_transpose;
        }
        for ms in el.findall("measure-style") {
            if ms.find("multiple-rest").is_some() {
                md.multirest = true;
            } else if let Some(first) = ms.child(0) {
                self.report.add("measure_style", bar(mi), Some(first.tag()));
            }
        }
        for sd in el.findall("staff-details") {
            if let Some(lines) = parse_int(sd.findtext("staff-lines")) {
                if lines != 5 && !pd.percussion {
                    self.report.add("staff_lines", bar(mi), None);
                }
            }
        }
        (divisions, cur_transpose)
    }

    /// The sounding pitch of a written one under `transpose`; a pitch the interval cannot
    /// spell gets the default spelling of its sounding key and a `transposition` report. Rest
    /// positions go through here too.
    fn sounding(&mut self, p: Spelled, key: i64, transpose: (i64, i64), mi: usize) -> Spelled {
        match transpose_pitch(&p, transpose.0, transpose.1) {
            Some(tp) => tp,
            None => {
                self.report.add("transposition", bar(mi), None);
                spell_default(key, quarter_part(p.halves))
            }
        }
    }

    /// A new event in `pd.events` (its id), or `last` when the note joins it as a
    /// chord member, or `None` for a note without pitch, unpitched or rest.
    #[allow(clippy::too_many_arguments)]
    fn note(
        &mut self,
        el: El<'d>,
        pd: &mut PartData,
        mi: usize,
        pos: Q,
        divisions: i64,
        last: Option<EvId>,
        transpose: Option<(i64, i64)>,
    ) -> Option<EvId> {
        for ch in el.children() {
            if !note_known(ch.tag()) {
                self.report
                    .add("other", bar(mi), Some(&format!("note/{}", ch.tag())));
            }
        }
        let is_chord = el.find("chord").is_some();
        let grace_el = el.find("grace");
        let staff = int_or(el.findtext("staff"), 1);
        // the interval spelled within seven sharps or flats of the staff's key; a key beyond
        // seven sounds as its enharmonic key, the notes respelled with it
        let written = self.keys.get(staff);
        let transpose = match transpose {
            Some(tr) => Some(fit_transpose(written, tr)),
            None => written
                .filter(|w| !(-7..=7).contains(w))
                .map(|w| fit_transpose(Some(w), (0, 0))),
        };
        let voice = match strip_space(el.findtext("voice").unwrap_or("1")) {
            "" => "1",
            v => v,
        };
        let mut head = Head::default();
        let rest_el = el.find("rest");
        if let Some(pit) = el.find("pitch") {
            let step_text = match pit.findtext("step") {
                Some("") | None => "C",
                Some(s) => s,
            };
            let step = lowercase(strip_space(step_text));
            let mut alter = parse_fraction(pit.findtext("alter")).map_or(0.0, Q::to_f64);
            let semitone = nearest_semitone(alter);
            if semitone != alter {
                self.report.add("microtone", bar(mi), None);
                alter = semitone;
            }
            let octave = int_or(pit.findtext("octave"), 4);
            let mut p = Spelled {
                step: step_of(&step).unwrap_or(ariolos_score::model::Step::C),
                halves: (alter * 2.0) as i8,
                octave,
            };
            let mut key = pitch_key(&p);
            if let Some(tr) = transpose {
                key = ck(key.checked_add(tr.1));
                // A percussion part keeps no pitch, so nothing to spell (or to report).
                if !pd.percussion {
                    p = self.sounding(p, key, tr, mi);
                }
            }
            if pd.percussion {
                let drum = self.drum_for(el, pd, Some(key), mi, None);
                head.drum = Some(drum);
                head.key = drum_key(drum).expect("a drum token has a key");
            } else {
                head.pitch = Some(p);
                head.key = key;
            }
        } else if let Some(unp) = el.find("unpitched") {
            let dstep_text = match unp.findtext("display-step") {
                Some("") | None => "C",
                Some(s) => s,
            };
            let dstep = lowercase(strip_space(dstep_text));
            let doct = int_or(unp.findtext("display-octave"), 4);
            let dkey = pitch_key(&Spelled {
                step: step_of(&dstep).unwrap_or(ariolos_score::model::Step::C),
                halves: 0,
                octave: doct,
            });
            let drum = self.drum_for(el, pd, None, mi, Some(dkey));
            head.drum = Some(drum);
            head.key = drum_key(drum).expect("a drum token has a key");
            pd.percussion = true;
        } else if rest_el.is_none() {
            return None;
        }
        if let Some(acc) = el.find("accidental") {
            if ["cautionary", "parentheses", "editorial"]
                .iter()
                .any(|a| acc.get(a) == Some("yes"))
            {
                head.accidental = Some(Accidental::Cautionary);
            }
        }
        if let Some(nh) = el.find("notehead") {
            let shape = match nh.text() {
                Some("") | None => "normal",
                Some(t) => t,
            };
            if !matches!(strip_space(shape), "normal" | "") && !pd.percussion {
                let detail = strip_space(nh.text().unwrap_or(""));
                self.report.add("notehead", bar(mi), Some(detail));
            }
        }
        for t in el.findall("tie") {
            match t.get("type") {
                Some("start") => head.tie_start = true,
                Some("stop") => head.tie_stop = true,
                _ => {}
            }
        }
        let notations: Vec<El<'d>> = el.findall("notations").collect();
        let mut local_starts = HashMap::new();
        let mut half_ties = HashMap::new();
        for t in notations.iter().flat_map(|n| n.findall("tied")) {
            match t.get("type") {
                Some("start") => {
                    local_starts.insert(t.get("number"), t);
                }
                Some("stop") => {
                    if let Some(start) = local_starts.remove(&t.get("number")) {
                        half_ties.insert(start.id(), true);
                        half_ties.insert(t.id(), false);
                    }
                }
                _ => {}
            }
        }
        for n in &notations {
            for t in n.findall("tied") {
                let direction = match t.get("orientation").or_else(|| t.get("placement")) {
                    Some("over" | "above") => Some(PostDir::Up),
                    Some("under" | "below") => Some(PostDir::Down),
                    _ => None,
                };
                if let Some(start) = half_ties.get(&t.id()) {
                    if *start {
                        head.post.push(Post::Command {
                            name: "repeatTie".into(),
                            dir: direction,
                        });
                    }
                    continue;
                }
                match t.get("type") {
                    Some("start") => head.tie_start = true,
                    Some("let-ring") => {
                        head.let_ring = true;
                        head.post.push(Post::Command {
                            name: "laissezVibrer".into(),
                            dir: direction,
                        });
                    }
                    Some("stop") => head.tie_stop = true,
                    _ => {}
                }
            }
        }

        if let Some(l) = last {
            if is_chord && rest_el.is_none() && pd.events[l].kind == EvKind::Note {
                let ev = &mut pd.events[l];
                self.notations(&notations, ev, &mut head, mi, true);
                ev.heads.push(head);
                return last;
            }
        }

        let dur = self.dur(el, divisions);
        let kind = if rest_el.is_none() {
            EvKind::Note
        } else {
            EvKind::Rest
        };
        let onset_dur = if grace_el.is_some() { Q::ZERO } else { dur };
        let mut ev = Ev::new(kind, staff, voice, mi, pos, onset_dur);
        let mut head_used = false;
        if let Some(rest_el) = rest_el {
            if rest_el.get("measure") == Some("yes") {
                ev.kind = EvKind::Mrest;
            }
            let display = (
                rest_el.findtext("display-step"),
                rest_el.findtext("display-octave"),
            );
            if let (Some(ds), Some(d_o)) = display {
                if !ds.is_empty() && !d_o.is_empty() && ev.kind == EvKind::Rest {
                    // an invalid step gives no position; a valid one sounds like a pitch.
                    if let Some(step) = step_of(&lowercase(strip_space(ds))) {
                        let mut p = Spelled {
                            step,
                            halves: 0,
                            octave: int_or(Some(d_o), 4),
                        };
                        if let Some(tr) = transpose.filter(|_| !pd.percussion) {
                            let key = ck(pitch_key(&p).checked_add(tr.1));
                            p = self.sounding(p, key, tr, mi);
                        }
                        ev.rest_pos = Some(p);
                    }
                }
            }
            if el.get("print-object") == Some("no") {
                ev.hidden = true;
            }
        } else {
            head_used = true;
        }
        if el.find("cue").is_some() {
            ev.cue = true;
            self.report.add("cue_notes", bar(mi), None);
        }
        if let Some(g) = grace_el {
            ev.grace = Some(if g.get("slash") == Some("yes") {
                GraceKind::SlashedGrace
            } else {
                GraceKind::Grace
            });
        }
        let typ = findtext_stripped(el, "type");
        if let Some(base) = type_base(typ) {
            ev.written = Some(Written {
                base,
                dots: el.findall("dot").count() as u32,
            });
        } else if !typ.is_empty() {
            self.report.add("tiny_durations", bar(mi), Some(typ));
        }
        if let Some(tm) = el.find("time-modification") {
            let a = parse_int(tm.findtext("actual-notes"));
            let n = parse_int(tm.findtext("normal-notes"));
            if let (Some(a), Some(n)) = (a, n) {
                if a != 0 && n != 0 && a != n {
                    ev.tm = Some((a, n));
                    let nt = findtext_stripped(tm, "normal-type");
                    if let Some(base @ ariolos_score::model::Base::Fraction(_)) = type_base(nt) {
                        let dots = tm.findall("normal-dot").count() as u32;
                        ev.tm_unit = Some(dur_value(base, dots));
                    }
                }
            }
        }
        let stem_beam = el
            .findall("beam")
            .find(|b| b.get("number").unwrap_or("1") == "1");
        if let Some(b) = stem_beam {
            if ev.grace.is_none() {
                ev.beam = Some(strip_space(b.text().unwrap_or("")).to_string());
            }
        }
        for (order, ly) in el.findall("lyric").enumerate() {
            self.lyric(ly, &mut ev, mi, order);
        }
        self.notations(&notations, &mut ev, &mut head, mi, false);
        if head_used {
            ev.heads.push(head);
        } else {
            // A rest has no head: its fingering stands on the event (`r4-3`). A whole-bar
            // rest has no place for one (`R1-3` is not drawn), so there it is reported.
            for p in head.post {
                if !matches!(p, Post::Fingering { .. } | Post::Verbatim { .. }) {
                    continue;
                }
                if ev.kind == EvKind::Rest {
                    Self::post(&mut ev, Some(p));
                } else {
                    let text = fingering_written(&p);
                    self.report.add("fingering_text", bar(mi), Some(&text));
                }
            }
        }
        pd.events.push(ev);
        Some(pd.events.len() - 1)
    }

    /// The drum token for an unpitched or percussion-part note.
    fn drum_for(
        &mut self,
        el: El<'d>,
        pd: &PartData,
        key: Option<i64>,
        mi: usize,
        display_key: Option<i64>,
    ) -> &'static str {
        let mut k: Option<i64> = None;
        if let Some(inst) = el.find("instrument") {
            k = pd.unpitched_keys.get(inst.get("id"));
        }
        if k.is_none() {
            k = pd.unpitched_keys.only();
        }
        if k.is_none() {
            k = key;
        }
        match k.and_then(drum_token) {
            Some(tok) => tok,
            None => {
                let shown = match k.or(display_key) {
                    Some(v) => v.to_string(),
                    None => "None".to_string(),
                };
                self.report
                    .add("percussion_unmapped", bar(mi), Some(&shown));
                "sn"
            }
        }
    }

    /// Adds a `<lyric>` to `ev`.
    fn lyric(&mut self, ly: El<'d>, ev: &mut Ev, mi: usize, order: usize) {
        // Either attribute can identify a lyric line. Defaulting every name-only
        // line to "1" would overwrite another verse on the same note.
        let number = ly.get("number").filter(|number| !number.is_empty());
        let name = ly.get("name").filter(|name| !name.is_empty());
        let verse = number.or(name).unwrap_or("1");
        let mut texts = vec![String::new()];
        let mut has_text = false;
        let mut first_syllabic = "single";
        let mut last_syllabic = "single";
        for child in ly.children() {
            match child.tag() {
                "text" => {
                    has_text = true;
                    // Formatting may split a syllable across several text nodes. Keep
                    // their spaces until the complete group has been read.
                    texts
                        .last_mut()
                        .unwrap()
                        .push_str(child.text().unwrap_or(""));
                }
                "elision" => {
                    texts.push(String::new());
                    last_syllabic = "single";
                }
                "syllabic" => {
                    last_syllabic = strip_space(child.text().unwrap_or("single"));
                    if texts.len() == 1 {
                        first_syllabic = last_syllabic;
                    }
                }
                _ => {}
            }
        }
        if !has_text {
            if ly.find("extend").is_some() {
                return; // a continuing extender carries no syllable
            }
            if ly.find("humming").is_some() || ly.find("laughing").is_some() {
                self.report.add("lyric_special", bar(mi), None);
            }
            return;
        }
        let texts = texts.into_iter().map(|t| clean_text(&t, 80)).collect();
        // MusicXML gives each elided part its own syllabic value. Only the first
        // part's incoming hyphen and the last part's outgoing hyphen cross notes.
        let before = matches!(first_syllabic, "end" | "middle");
        let after = matches!(last_syllabic, "begin" | "middle");
        let syllabic = match (before, after) {
            (false, false) => "single",
            (false, true) => "begin",
            (true, false) => "end",
            (true, true) => "middle",
        };
        let stanza = ly
            .get("name")
            // An explicit empty name clears a previous label. Only an absent name
            // falls back to the lyric number.
            .or_else(|| {
                ly.get("number")
                    .filter(|number| !strip_space(number).is_empty())
            })
            .map(|label| clean_text(label, 80));
        let extend = ly
            .find("extend")
            .is_some_and(|e| e.get("type").unwrap_or("start") == "start");
        ev.lyrics.insert(
            verse.to_string(),
            Lyric {
                texts,
                syllabic: strip_space(syllabic).to_string(),
                extend,
                stanza,
                name_order: (number.is_none() && name.is_some()).then_some(order),
            },
        );
    }

    /// Slurs, tuplets, glissandi, articulations, ornaments, technical marks,
    /// dynamics, fermatas, arpeggios. `head` is the note's head before it joins `ev.heads`.
    fn notations(
        &mut self,
        notations: &[El<'d>],
        ev: &mut Ev,
        head: &mut Head,
        mi: usize,
        _chord_member: bool,
    ) {
        let articulation_post = |name: &str| Post::Articulation {
            name: name.to_string(),
            dir: None,
        };
        let command_post = |name: &str| Post::Command {
            name: name.to_string(),
            dir: None,
        };
        for n in notations {
            for ch in n.children() {
                let t = ch.tag();
                match t {
                    "tied" => {}
                    "slur" => {
                        let ty = ch.get("type");
                        if let Some(ty @ ("start" | "stop")) = ty {
                            let s = Slur {
                                start: ty == "start",
                                number: ch.get("number").unwrap_or("1").to_string(),
                            };
                            if !ev.slurs.contains(&s) {
                                ev.slurs.push(s);
                            }
                        }
                    }
                    "tuplet" => match ch.get("type") {
                        Some("start") => ev.tup_start = true,
                        Some("stop") => ev.tup_stop = true,
                        _ => {}
                    },
                    "glissando" | "slide" => match ch.get("type") {
                        Some("start") => {
                            ev.gliss_start = Some(ch.id());
                            Self::post(ev, Some(command_post("glissando")));
                        }
                        Some("stop") => ev.gliss_stop = Some(ch.id()),
                        _ => {}
                    },
                    "articulations" => {
                        for a in ch.children() {
                            if let Some(name) = articulation(a.tag()) {
                                Self::post(ev, Some(articulation_post(name)));
                                if is_shortening(a.tag()) {
                                    ev.short_ok = true;
                                }
                            } else if a.tag() == "other-articulation"
                                && strip_space(a.text().unwrap_or("")) == "espressivo"
                            {
                                Self::post(ev, Some(articulation_post("espressivo")));
                            } else if a.tag() == "breath-mark" || a.tag() == "caesura" {
                                let name = if a.tag() == "breath-mark" {
                                    "breathe"
                                } else {
                                    "caesura"
                                };
                                if ev.grace.is_some() {
                                    self.report.add("articulation", bar(mi), Some(name));
                                    continue;
                                }
                                let present = ev
                                    .after
                                    .iter()
                                    .any(|x| matches!(x, Item::Command(c) if c.name == name));
                                if !present {
                                    ev.after.push(Item::Command(Command {
                                        name: name.to_string(),
                                    }));
                                }
                            } else {
                                self.report.add("articulation", bar(mi), Some(a.tag()));
                            }
                        }
                    }
                    "ornaments" => {
                        let has_wavy = ch
                            .children()
                            .any(|o| o.tag() == "wavy-line" && o.get("type") == Some("start"));
                        for o in ch.children() {
                            let tag = o.tag();
                            if let Some(name) = ornament(tag) {
                                if tag == "trill-mark" && has_wavy {
                                    continue; // \startTrillSpan prints the "tr" itself
                                }
                                Self::post(ev, Some(articulation_post(name)));
                                if matches!(tag, "shake" | "delayed-turn" | "delayed-inverted-turn")
                                {
                                    self.report.add("ornament_simplified", bar(mi), Some(tag));
                                }
                            } else if tag == "wavy-line" {
                                match o.get("type") {
                                    Some("start") => {
                                        let placement = o.get("placement").or_else(|| {
                                            ch.children()
                                                .find(|n| n.tag() == "trill-mark")
                                                .and_then(|n| n.get("placement"))
                                        });
                                        let dir = match placement {
                                            Some("above") => Some(PostDir::Up),
                                            Some("below") => Some(PostDir::Down),
                                            _ => None,
                                        };
                                        Self::post(
                                            ev,
                                            Some(Post::Command {
                                                name: "startTrillSpan".to_string(),
                                                dir,
                                            }),
                                        )
                                    }
                                    Some("stop") => {
                                        ev.trill_stops = ev.trill_stops.saturating_add(1)
                                    }
                                    _ => {}
                                }
                            } else if tag == "tremolo" {
                                let ttype = o.get("type").unwrap_or("single");
                                let strokes = int_or(o.text(), 1);
                                if ttype == "single" && strokes > 0 {
                                    let base = match ev.written {
                                        Some(Written {
                                            base: ariolos_score::model::Base::Fraction(b),
                                            ..
                                        }) => i64::from(b),
                                        _ => 4,
                                    };
                                    let bit_length = i64::from(64 - base.leading_zeros());
                                    let flags = (bit_length - 3).max(0);
                                    ev.tremolo = Some(ck(strokes.checked_add(2 + flags)));
                                } else if ttype == "start" || ttype == "stop" {
                                    if ttype == "start" {
                                        self.report.add("tremolo_two_note", bar(mi), None);
                                    }
                                } else {
                                    self.report.add(
                                        "ornament",
                                        bar(mi),
                                        Some(&format!("tremolo {ttype}")),
                                    );
                                }
                            } else if tag == "accidental-mark" {
                                self.report.add("accidental_mark", bar(mi), None);
                            } else {
                                self.report.add("ornament", bar(mi), Some(tag));
                            }
                        }
                    }
                    "technical" => {
                        for tc in ch.children() {
                            if let Some(name) = technical(tc.tag()) {
                                Self::post(ev, Some(articulation_post(name)));
                            } else if tc.tag() == "fingering" {
                                let v = strip_space(tc.text().unwrap_or(""));
                                let digit = single_digit(v);
                                // A change: "4" then substitution="yes" parts on the same note,
                                // or one "4-5" text.
                                let substitution = tc.get("substitution") == Some("yes");
                                if substitution
                                    && digit.is_some_and(|d| join_substitution(&mut head.post, d))
                                {
                                    continue;
                                }
                                if let Some(d) = digit {
                                    head.post.push(Post::Fingering {
                                        value: FingeringValue::Number(i64::from(d)),
                                        dir: None,
                                    });
                                } else if let Some(change) = finger_text_change(v) {
                                    head.post.push(change);
                                } else if !v.is_empty() {
                                    self.report.add("fingering_text", bar(mi), Some(v));
                                }
                            } else if tc.tag() == "string" {
                                // strict notation writes no string numbers (`\1`)
                                self.report.add("technical", bar(mi), Some("string"));
                            } else {
                                self.report.add("technical", bar(mi), Some(tc.tag()));
                            }
                        }
                    }
                    "dynamics" => {
                        for d in ch.children() {
                            let p = dynamic_post(d, &mut self.report, BarLabel::Index(mi));
                            Self::post(ev, p);
                        }
                    }
                    "fermata" => {
                        let shape = strip_space(ch.text().unwrap_or(""));
                        let dir = (ch.get("type") == Some("inverted")).then_some(PostDir::Down);
                        // One inverted fermata a note: a second sign below would follow the
                        // first's word, which reads as one longer word (`order_post`).
                        let below = |p: &Post| {
                            matches!(
                                p,
                                Post::Articulation {
                                    dir: Some(PostDir::Down),
                                    ..
                                }
                            )
                        };
                        if dir.is_some() && ev.post.iter().any(below) {
                            self.report.add("articulation", bar(mi), Some("fermata"));
                            continue;
                        }
                        Self::post(
                            ev,
                            Some(Post::Articulation {
                                name: fermata(shape).to_string(),
                                dir,
                            }),
                        );
                    }
                    "arpeggiate" => Self::post(ev, Some(command_post("arpeggio"))),
                    "non-arpeggiate" => self.report.add("non_arpeggiate", bar(mi), None),
                    "accidental-mark" => self.report.add("accidental_mark", bar(mi), None),
                    "other-notation" => self.report.add("other_notation", bar(mi), None),
                    "footnote" | "level" => {}
                    _ => self
                        .report
                        .add("other", bar(mi), Some(&format!("notations/{t}"))),
                }
            }
        }
    }

    /// Appends `p` unless present.
    fn post(ev: &mut Ev, p: Option<Post>) {
        if let Some(p) = p {
            if !ev.post.contains(&p) {
                ev.post.push(p);
            }
        }
    }
}

/// The value of `v` when it is one ASCII digit.
fn single_digit(v: &str) -> Option<u8> {
    (v.len() == 1 && v.as_bytes()[0].is_ascii_digit()).then(|| v.as_bytes()[0] - b'0')
}

/// `\finger "4-5"` for the given fingers, checked by the shared reader.
fn finger_change(fingers: &[u8]) -> Post {
    let digits: Vec<String> = fingers.iter().map(u8::to_string).collect();
    let lily = format!("\\finger \"{}\"", digits.join("-"));
    debug_assert!(ariolos_score::vocab::finger_post(&lily).is_some());
    Post::Verbatim { lily }
}

/// A `substitution="yes"` finger joins the note's last fingering, wherever it stands among the
/// note's technical marks; `false` when there is none or it already has five fingers.
fn join_substitution(post: &mut [Post], finger: u8) -> bool {
    let last = post.iter_mut().rev().find_map(|p| {
        let fingers = match &*p {
            Post::Fingering {
                value: FingeringValue::Number(n),
                ..
            } => vec![u8::try_from(*n).ok()?],
            Post::Verbatim { lily } => ariolos_score::vocab::finger_post(lily)?.fingers,
            _ => return None,
        };
        Some((p, fingers))
    });
    match last {
        Some((p, mut fingers)) if fingers.len() < 5 => {
            fingers.push(finger);
            *p = finger_change(&fingers);
            true
        }
        _ => false,
    }
}

/// The fingering a post holds as MusicXML writes it: "3", "4-5".
fn fingering_written(p: &Post) -> String {
    let fingers = match p {
        Post::Fingering {
            value: FingeringValue::Number(n),
            ..
        } => return n.to_string(),
        Post::Verbatim { lily } => ariolos_score::vocab::finger_post(lily).map(|f| f.fingers),
        _ => None,
    };
    fingers.map_or_else(String::new, |f| {
        f.iter().map(u8::to_string).collect::<Vec<_>>().join("-")
    })
}

/// One `<fingering>` whose text is a change ("4-5"), read with the shared `finger_post`.
fn finger_text_change(v: &str) -> Option<Post> {
    if !v.contains('-') {
        return None;
    }
    let fp = ariolos_score::vocab::finger_post(&format!("\\finger \"{v}\""))?;
    (fp.fingers.len() > 1).then(|| finger_change(&fp.fingers))
}

/// The post of a dynamic; the builder passes bar labels, the reader measure indexes.
pub fn dynamic_post(d: El<'_>, report: &mut Report, bar: BarLabel) -> Option<Post> {
    let name = d.tag();
    if is_dynamic(name) {
        return Some(Post::Dynamic {
            value: name.to_string(),
            dir: None,
        });
    }
    // Strict notation has no `\markup { \dynamic … }`: the nearest dynamic, or the letters
    // in italics below the staff.
    if let Some(nearest) = dynamic_nearest(name) {
        report.add("dynamic", Some(bar), Some(name));
        return Some(match nearest {
            Nearest::Dynamic(value) => Post::Dynamic {
                value: value.to_string(),
                dir: None,
            },
            Nearest::Italic => Post::Markup {
                lily: format!("\\markup {{ \\italic {} }}", quote(name)),
                dir: Some(PostDir::Down),
            },
        });
    }
    if name == "other-dynamics" {
        let txt = clean_text(d.text().unwrap_or(""), 40);
        // a dynamic written as itself; every one matches `[pfmrsznP]+`
        if is_dynamic(&txt) {
            return Some(Post::Dynamic {
                value: txt,
                dir: None,
            });
        }
        // a crescendo word: the command (strict notation refuses the word as text)
        if let Some(command) = crate::tables::spelled_hairpin(&txt) {
            report.add("text_spanner", Some(bar), Some(txt.trim()));
            return Some(Post::Hairpin {
                value: command.to_string(),
                dir: None,
            });
        }
        if !txt.is_empty() {
            return Some(Post::Text {
                text: txt,
                dir: Some(PostDir::Down),
            });
        }
        return None;
    }
    report.add("dynamic", Some(bar), Some(name));
    None
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::container::load_score_element;

    fn fr(q: Q) -> Value {
        json!(q.to_string())
    }

    fn pitch(p: &Option<Spelled>) -> Value {
        match p {
            None => Value::Null,
            Some(p) => json!([p.step.letter().to_string(), p.halves, p.octave]),
        }
    }

    /// The reader's state as JSON, in the shape of the stored expectations.
    fn dump_ev(e: &Ev) -> Value {
        let heads: Vec<Value> = e
            .heads
            .iter()
            .map(|h| {
                json!({
                    "pitch": pitch(&h.pitch), "drum": h.drum, "key": h.key,
                    "tie_start": h.tie_start, "tie_stop": h.tie_stop, "let_ring": h.let_ring,
                    "accidental": h.accidental.map(|_| "cautionary"), "post": h.post,
                })
            })
            .collect();
        let lyrics: serde_json::Map<String, Value> = e
            .lyrics
            .iter()
            .map(|(k, l)| (k.clone(), json!([l.texts, l.syllabic, l.extend])))
            .collect();
        json!({
            "kind": match e.kind {
                EvKind::Note => "note",
                EvKind::Rest => "rest",
                EvKind::Mrest => "mrest",
                EvKind::Skip => "skip",
            },
            "staff": e.staff, "voice": e.voice, "measure": e.measure,
            "onset": fr(e.onset), "dur": fr(e.dur), "heads": heads,
            "written": e.written.map(|w| json!([w.base, w.dots])),
            "tm": e.tm.map(|(a, n)| json!([a, n])), "tm_unit": e.tm_unit.map(fr),
            "tup": [e.tup_start, e.tup_stop], "grace": e.grace.map(GraceKind::name),
            "post": e.post,
            "slurs": e.slurs.iter().map(|s| json!([if s.start { "start" } else { "stop" }, s.number])).collect::<Vec<_>>(),
            "beam": e.beam, "lyrics": lyrics, "rest_pos": pitch(&e.rest_pos),
            "tremolo": e.tremolo, "after": e.after,
            "flags": [e.cue, e.short_ok, e.hidden, e.trill_stops > 0],
        })
    }

    fn dump_attr(a: &Attr) -> Value {
        let (kind, v) = match &a.value {
            AttrValue::Key { fifths, mode } => ("key", json!([fifths, mode])),
            AttrValue::Time(t) => (
                "time",
                json!([
                    fr(t.total),
                    t.spec.as_ref().map(|(n, d)| json!([n, d])),
                    t.symbol
                ]),
            ),
            AttrValue::Clef {
                sign,
                line,
                octave_change,
            } => ("clef", json!([sign, line, octave_change])),
            AttrValue::Transpose {
                diatonic,
                chromatic,
            } => ("transpose", json!([diatonic, chromatic])),
        };
        json!([fr(a.pos), kind, a.staff, v])
    }

    fn dump_part(doc: &Doc, pd: &PartData) -> Value {
        let measures: Vec<Value> = pd
            .measures
            .iter()
            .map(|md| {
                json!({
                    "number": md.number, "implicit": md.implicit, "length": fr(md.length),
                    "multirest": md.multirest,
                    "events": md.events.iter().map(|&i| dump_ev(&pd.events[i])).collect::<Vec<_>>(),
                    "attrs": md.attrs.iter().map(dump_attr).collect::<Vec<_>>(),
                    "dirs": md.dirs.iter().map(|d| json!([fr(d.pos), d.staff, d.voice, d.placement, doc.el(d.el).tag(), d.measure])).collect::<Vec<_>>(),
                    "sounds": md.sounds.iter().map(|(p, _)| fr(*p)).collect::<Vec<_>>(),
                    "barlines": md.barlines.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({
            "pid": pd.pid, "name": pd.name, "abbrev": pd.abbrev, "program": pd.program,
            "sound": pd.sound, "percussion": pd.percussion,
            "unpitched": pd.unpitched_keys.entries().iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "staves": pd.staves, "measures": measures,
        })
    }

    /// `read_musicxml`'s reading steps: part list, then every listed part with a `<part>`.
    fn read(
        xml: &str,
    ) -> (
        Doc,
        Result<Vec<PartData>, ImportFailure>,
        Report,
        Vec<Group>,
    ) {
        let doc = load_score_element(xml.as_bytes()).expect("a score");
        let (res, report, groups) = {
            let mut rd = Reader::new(&doc, BTreeMap::new());
            let res = rd.read_part_list().and_then(|(mut infos, order)| {
                let mut part_els: HashMap<String, ElId> = HashMap::new();
                for p in doc.el(doc.root()).findall("part") {
                    if let Some(id) = p.get("id") {
                        part_els.insert(id.to_string(), p.id());
                    }
                }
                let mut parts = Vec::new();
                for pid in order {
                    let mut pd = infos.remove(&pid).unwrap();
                    if let Some(&el) = part_els.get(&pid) {
                        rd.read_part(&mut pd, el)?;
                    }
                    parts.push(pd);
                }
                Ok(parts)
            });
            (res, rd.report.clone(), rd.groups.clone())
        };
        (doc, res, report, groups)
    }

    fn dump(xml: &str) -> Value {
        let (doc, res, report, groups) = read(xml);
        let mut out = serde_json::Map::new();
        match res {
            Ok(parts) => {
                out.insert(
                    "parts".into(),
                    parts.iter().map(|p| dump_part(&doc, p)).collect(),
                );
                out.insert(
                    "groups".into(),
                    groups
                        .iter()
                        .map(|g| {
                            // every listed part is in `parts`, in list order
                            let ids: Vec<&str> = parts[g.listed.clone()]
                                .iter()
                                .map(|p| p.pid.as_str())
                                .collect();
                            json!({"symbol": g.symbol, "parts": ids})
                        })
                        .collect(),
                );
            }
            Err(e) => {
                out.insert("failure".into(), json!(e.code.code()));
            }
        }
        let report: serde_json::Map<String, Value> = report
            .as_list()
            .into_iter()
            .map(|e| (e.code, json!([e.count, e.bars, e.details])))
            .collect();
        out.insert("report".into(), Value::Object(report));
        Value::Object(out)
    }

    fn check(xml: &str, want: &str) {
        check_with(xml, want, &[]);
    }

    /// `check` with the expected text patched by `differences`, and with no measure keeping
    /// its chord symbols.
    fn check_with(xml: &str, want: &str, differences: &[(&str, &str)]) {
        let mut want = want
            .replace(r#""harmonies":[],"#, "")
            .replace(r#""harmonies":["1/2"],"#, "");
        for (from, to) in differences {
            assert!(want.contains(from), "{from}");
            want = want.replace(from, to);
        }
        let want = want.as_str();
        let expected: Value = serde_json::from_str(want).unwrap();
        let got = dump(xml);
        if got != expected {
            panic!(
                "reader differs from the expected dump\n got: {}\nwant: {}",
                serde_json::to_string(&got).unwrap(),
                want
            );
        }
    }

    #[test]
    fn reads_the_part_list() {
        check(PART_LIST_XML, PART_LIST_EXPECTED);
    }

    #[test]
    fn reads_attributes() {
        // the chord symbol is reported as not imported
        check_with(
            ATTRIBUTES_XML,
            ATTRIBUTES_EXPECTED,
            &[(
                r#""figured_bass":[1,[0],[]]"#,
                r#""chord_symbols":[1,[0],[]],"figured_bass":[1,[0],[]]"#,
            )],
        );
    }

    #[test]
    fn reads_notes() {
        // a display-step outside a-g gives no rest position. Quarter tones become the
        // nearest semitone, toward the natural between two (strict notation has none): H
        // (read as C) a quarter flat is C, A 1.75 up is A double sharp, three microtones.
        check_with(
            NOTES_XML,
            NOTES_EXPECTED,
            &[
                (r#""rest_pos":["x",0,4]"#, r#""rest_pos":null"#),
                (r#""pitch":["c",-1,4]"#, r#""pitch":["c",0,4]"#),
                (
                    r#""key":70,"let_ring":false,"pitch":["a",3,4]"#,
                    r#""key":71,"let_ring":false,"pitch":["a",4,4]"#,
                ),
                (r#""microtone":[2,[0],[]]"#, r#""microtone":[3,[0],[]]"#),
                // the final elided part has no outgoing hyphen, so the lyric is `single`
                (
                    r#"[["Hal","le"],"begin",true]"#,
                    r#"[["Hal","le"],"single",true]"#,
                ),
                // half ties are kept as notation posts
                (r#""let_ring":[1,[0],[]],"#, ""),
                (
                    r#""pitch":["e",-2,4],"post":[]"#,
                    r#""pitch":["e",-2,4],"post":[{"kind":"command","name":"laissezVibrer"}]"#,
                ),
            ],
        );
    }

    #[test]
    fn reads_notations() {
        // The reader keeps a fingering on a rest on the event. Strict
        // notation has no string numbers (reported) and no `\markup { \dynamic … }`: sffz is
        // the nearest dynamic, sfz (reported).
        check_with(
            NOTATIONS_XML,
            NOTATIONS_EXPECTED,
            &[
                (
                    r#""onset":"1/2","post":[{"kind":"dynamic","value":"ff"}]"#,
                    r#""onset":"1/2","post":[{"kind":"dynamic","value":"ff"},{"kind":"fingering","value":2}]"#,
                ),
                (
                    r#"{"kind":"fingering","value":3},{"kind":"string_number","value":2}"#,
                    r#"{"kind":"fingering","value":3}"#,
                ),
                (
                    r#"{"dir":"down","kind":"markup","lily":"\\markup { \\dynamic sffz }"}"#,
                    r#"{"kind":"dynamic","value":"sfz"}"#,
                ),
                (
                    r#""dynamic":[1,[0],["wedge"]]"#,
                    r#""dynamic":[2,[0],["sffz","wedge"]]"#,
                ),
                (
                    r#""technical":[1,[0],["pluck"]]"#,
                    r#""technical":[3,[0],["string","pluck"]]"#,
                ),
            ],
        );
    }

    #[test]
    fn reads_drums() {
        check(DRUMS_XML, DRUMS_EXPECTED);
    }

    #[test]
    fn part_ids_must_be_unique_and_present() {
        let no_id = "<score-partwise><part-list><score-part><part-name>x</part-name></score-part></part-list></score-partwise>";
        assert_eq!(read(no_id).1.unwrap_err().code, FailureCode::BadFile);
        let twice = "<score-partwise><part-list><score-part id='P'/><score-part id='P'/></part-list></score-partwise>";
        assert_eq!(read(twice).1.unwrap_err().code, FailureCode::BadFile);
        let no_list = "<score-partwise><part id='P'/></score-partwise>";
        assert_eq!(read(no_list).1.unwrap_err().code, FailureCode::BadFile);
    }

    #[test]
    fn measure_cap() {
        let xml = format!(
            "<score-partwise><part-list><score-part id='P'/></part-list><part id='P'>{}</part></score-partwise>",
            "<measure/>".repeat(MAX_MEASURES + 1)
        );
        assert_eq!(read(&xml).1.unwrap_err().code, FailureCode::TooLarge);
    }

    /// One part with a Bb transposition (`(dia, chrom)` in the score's terms) and `body` as its
    /// first measure.
    fn transposed(transpose: &str, body: &str) -> String {
        format!(
            "<score-partwise><part-list><score-part id='P'/></part-list><part id='P'><measure>\
             <attributes><key><fifths>2</fifths></key>{transpose}</attributes>{body}</measure>\
             <measure><harmony><root><root-step>C</root-step></root></harmony>\
             <attributes><key><fifths>0</fifths></key><transpose><diatonic>0</diatonic><chromatic>0</chromatic></transpose></attributes>\
             </measure></part></score-partwise>"
        )
    }

    #[test]
    fn keys_carry_the_transposition_in_effect() {
        let xml = transposed(
            "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose>",
            "<harmony><root><root-step>D</root-step></root></harmony>",
        );
        let (_, res, report, _) = read(&xml);
        let parts = res.unwrap();
        let m = &parts[0].measures;
        // the key before the <transpose> of the same element uses it.
        assert!(m[0].attrs.iter().all(|a| a.transpose == Some((-1, -2))));
        // The next measure's key uses the new (0, 0).
        assert!(m[1].attrs.iter().all(|a| a.transpose == Some((0, 0))));
        // the chord symbols are not imported; the report says so.
        let codes: Vec<String> = report.as_list().iter().map(|r| r.code.clone()).collect();
        assert_eq!(codes, ["chord_symbols"]);
    }

    #[test]
    fn sounding_rest_positions_and_unspellable_pitches() {
        // a rest position sounds like a pitch; an invalid step gives none.
        let xml = transposed(
            "<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose>",
            "<note><rest><display-step>B</display-step><display-octave>4</display-octave></rest><duration>1</duration></note>\
             <note><rest><display-step>H</display-step><display-octave>4</display-octave></rest><duration>1</duration></note>\
             <note><pitch><step>C</step><alter>-2</alter><octave>5</octave></pitch><duration>1</duration></note>\
             <note><pitch><step>C</step><alter>0.5</alter><octave>5</octave></pitch><duration>1</duration></note>",
        );
        let (_, res, report, _) = read(&xml);
        let parts = res.unwrap();
        let pd = &parts[0];
        let evs: Vec<&Ev> = pd.measures[0]
            .events
            .iter()
            .map(|&i| &pd.events[i])
            .collect();
        let sp = |step, halves, octave| Spelled {
            step,
            halves,
            octave,
        };
        use ariolos_score::model::Step;
        assert_eq!(evs[0].rest_pos, Some(sp(Step::A, 0, 4)));
        assert_eq!(evs[1].rest_pos, None);
        // written Cbb5 down a major second needs a triple flat: the sounding key 68 (Ab4)
        // in the default spelling, reported.
        assert_eq!(evs[2].heads[0].key, 68);
        assert_eq!(evs[2].heads[0].pitch, Some(sp(Step::A, -2, 4)));
        // Written C5 + 1/2, a quarter tone (written C5, reported), down a major second: Bb4.
        assert_eq!(evs[3].heads[0].pitch, Some(sp(Step::B, -2, 4)));
        assert!(report.as_list().iter().any(|e| e.code == "microtone"));
        let entries = report.as_list();
        let tr: Vec<_> = entries
            .iter()
            .filter(|e| e.code == "transposition")
            .collect();
        assert_eq!(tr.len(), 1);
        assert_eq!(tr[0].count, 1);
    }

    const PART_LIST_XML: &str = r##"<score-partwise version="4.0"><part-list>
<part-group type="start" number="1"><group-symbol> bracket </group-symbol></part-group>
<score-part id="P1"><part-name>Flute&#9;1 &#x200B; x</part-name><part-abbreviation>Fl.</part-abbreviation>
<score-instrument id="P1-I1"><instrument-sound>  </instrument-sound></score-instrument>
<score-instrument id="P1-I2"><instrument-sound> wind.flutes.flute </instrument-sound></score-instrument>
<midi-instrument id="P1-I1"><midi-program>0</midi-program></midi-instrument>
<midi-instrument id="P1-I2"><midi-program>74</midi-program></midi-instrument></score-part>
<part-group type="start" number="2"><group-symbol>none</group-symbol></part-group>
<score-part id="P2"><part-name>Drums</part-name>
<midi-instrument id="P2-X1"><midi-unpitched>39</midi-unpitched></midi-instrument>
<midi-instrument><midi-unpitched>43</midi-unpitched><midi-program>200</midi-program></midi-instrument>
<midi-instrument id="P2-X1"><midi-unpitched>37</midi-unpitched></midi-instrument></score-part>
<part-group type="stop" number="2"/>
<part-group type="start" number="1"><group-symbol>brace</group-symbol></part-group>
<score-part id="P3"><part-name/></score-part>
<part-group type="stop" number="1"/>
<part-group type="stop" number="9"/>
</part-list>
<part id="P1"><measure number="1"><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure></part>
<part id="P2"><measure><note><unpitched/><duration>1</duration><instrument id="P2-X1"/></note></measure></part>
</score-partwise>"##;
    const PART_LIST_EXPECTED: &str = r##"{"groups":[{"parts":["P3"],"symbol":"brace"}],"parts":[{"abbrev":"Fl.","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":60,"let_ring":false,"pitch":["c",0,4],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"1/4","multirest":false,"number":"1","sounds":[]}],"name":"Flute 1 x","percussion":false,"pid":"P1","program":73,"sound":"wind.flutes.flute","staves":1,"unpitched":[]},{"abbrev":"","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"bd","key":36,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"1/4","multirest":false,"number":"1","sounds":[]}],"name":"Drums","percussion":true,"pid":"P2","program":null,"sound":"","staves":1,"unpitched":[["P2-X1",36],[null,42]]},{"abbrev":"","measures":[],"name":"","percussion":false,"pid":"P3","program":null,"sound":"","staves":1,"unpitched":[]}],"report":{}}"##;
    const ATTRIBUTES_XML: &str = r##"<score-partwise><part-list><score-part id="P1"><part-name>Clarinet in Bb</part-name></score-part></part-list>
<part id="P1">
<measure number="0" implicit="yes">
<attributes><divisions>2</divisions><staves>12</staves>
<key><fifths>2</fifths><mode> Minor </mode></key>
<key number="2"><fifths>-1</fifths><mode>blues</mode></key>
<key><fifths>x</fifths></key>
<key><fifths>0</fifths><mode>none</mode></key>
<key><fifths>1</fifths><mode/></key>
<time symbol="common"><beats>4</beats><beat-type>4</beat-type></time>
<time><beats>3+2</beats><beat-type>8</beat-type></time>
<time><beats>2</beats><beat-type>4</beat-type><beats>3</beats><beat-type>0</beat-type></time>
<time><beats>x</beats><beat-type>4</beat-type></time>
<time><senza-misura/></time>
<time><beats>3</beats></time>
<clef number="2"><sign> F </sign><line>4</line></clef>
<clef><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef>
<transpose><diatonic>-1</diatonic><chromatic>-2</chromatic><octave-change>-1</octave-change><double/></transpose>
<transpose><diatonic>5</diatonic></transpose>
<measure-style><multiple-rest>2</multiple-rest></measure-style>
<measure-style><slash type="start"/></measure-style>
<measure-style/>
<staff-details><staff-lines>4</staff-lines></staff-details>
<staff-details><staff-lines>5</staff-lines></staff-details>
</attributes>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration></note>
<backup><duration>8</duration></backup>
<forward><duration>3</duration></forward>
<direction placement="above"><direction-type><words>a</words></direction-type><offset sound="yes">2</offset><staff>2</staff><voice> 3 </voice></direction>
<direction><direction-type><words>b</words></direction-type><offset>-20</offset></direction>
<direction><direction-type><words>c</words></direction-type><offset sound="yes">-20</offset></direction>
<harmony><root><root-step>C</root-step></root><offset>1</offset></harmony>
<barline location="middle"/><barline/><barline location="left"/>
<sound tempo="80"/><figured-bass/><print/><link/><mystery/>
<attributes><divisions>0</divisions></attributes>
<note><pitch><step>E</step><octave>5</octave></pitch><duration>-1</duration></note>
<note><pitch><step>F</step><octave>5</octave></pitch><duration>1/2</duration></note>
</measure>
<measure><attributes><transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose><key><fifths>3</fifths></key></attributes>
<note><pitch><step>G</step><alter>1</alter><octave>4</octave></pitch><duration>4</duration></note></measure>
</part></score-partwise>"##;
    const ATTRIBUTES_EXPECTED: &str = r##"{"groups":[],"parts":[{"abbrev":"","measures":[{"attrs":[["0","key",null,[2,"minor"]],["0","key",2,[-1,"major"]],["0","key",null,[0,"major"]],["0","key",null,[1,"major"]],["0","time",null,["1",[[4],4],"common"]],["0","time",null,["5/8",[[3,2],8],null]],["0","time",null,["5/4",null,null]],["0","clef",2,["F",4,0]],["0","clef",1,["G",2,-1]],["0","transpose",null,[-15,-26]]],"barlines":["right","left"],"dirs":[["5/8",2,"3","above","direction",0],["3/8",1,"","","direction",0],["0",1,"","","direction",0]],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":48,"let_ring":false,"pitch":["c",0,3],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"0","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":50,"let_ring":false,"pitch":["d",0,3],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"3/8","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/16","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":51,"let_ring":false,"pitch":["e",-2,3],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"3/8","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":["1/2"],"implicit":true,"length":"7/16","multirest":true,"number":"0","sounds":["3/8"]},{"attrs":[["0","key",null,[3,"major"]],["0","transpose",null,[-1,-2]]],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/2","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":66,"let_ring":false,"pitch":["f",2,4],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":1,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"1/2","multirest":false,"number":"2","sounds":[]}],"name":"Clarinet in Bb","percussion":false,"pid":"P1","program":null,"sound":"","staves":8,"unpitched":[]}],"report":{"barline_middle":[1,[0],[]],"figured_bass":[1,[0],[]],"key_mode":[1,[0],["blues"]],"key_nonstandard":[1,[0],[]],"measure_style":[1,[0],["slash"]],"other":[1,[0],["mystery"]],"senza_misura":[1,[0],[]],"staff_lines":[1,[0],[]],"time_composite":[2,[0],[]]}}"##;
    const NOTES_XML: &str = r##"<score-partwise><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
<part id="P1"><measure number="1"><attributes><divisions>4</divisions></attributes>
<note print-object="no"><pitch><step> e </step><alter>-1</alter><octave>4</octave></pitch><duration>4</duration><voice/><type>quarter</type><dot/><stem>up</stem><accidental parentheses="yes">flat</accidental><notehead>x</notehead><bend/><tie type="start"/><notations><tied type="let-ring"/><tied type="stop"/></notations></note>
<note><chord/><pitch><step>G</step><alter>0.25</alter><octave>4</octave></pitch><duration>4</duration><notehead>normal</notehead></note>
<note><chord/><pitch><step>H</step><alter>-0.5</alter></pitch><duration>4</duration><accidental editorial="no"/></note>
<note><grace slash="yes"/><pitch><step>A</step><alter>1.75</alter><octave>4</octave></pitch><duration>2</duration><type>eighth</type><beam number="1">begin</beam></note>
<note><chord/><grace/><pitch><step>B</step><octave>4</octave></pitch></note>
<note><rest measure="yes"><display-step>B</display-step><display-octave>4</display-octave></rest><duration>4</duration><voice>2</voice><staff>2</staff><type>whole</type></note>
<note><chord/><rest><display-step>x</display-step><display-octave>4</display-octave></rest><duration>4</duration></note>
<note print-object="no"><rest><display-step>F</display-step><display-octave>5</display-octave></rest><duration>2</duration><type>256th</type><cue/></note>
<note><cue/><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><type> 16th </type><dot/><dot/>
 <time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes><normal-type>eighth</normal-type><normal-dot/></time-modification>
 <beam number="2">x</beam><beam>  continue </beam>
 <lyric number="2"><syllabic> begin </syllabic><text>Hal&#x9f;</text><elision/><text>le</text><extend/></lyric>
 <lyric><extend type="stop"/></lyric><lyric number=""><humming/></lyric><lyric><text/><extend type="stop"/></lyric></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration><type>long</type>
 <time-modification><actual-notes>2</actual-notes><normal-notes>2</normal-notes></time-modification></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>2</duration><type>breve</type>
 <time-modification><actual-notes>5</actual-notes><normal-notes>4</normal-notes><normal-type>breve</normal-type></time-modification></note>
<note><unpitched/><duration>1</duration></note>
<note/>
<note><chord/><pitch><step>F</step><octave>5</octave></pitch><duration>9</duration></note>
</measure></part></score-partwise>"##;
    const NOTES_EXPECTED: &str = r##"{"groups":[],"parts":[{"abbrev":"","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":"cautionary","drum":null,"key":63,"let_ring":true,"pitch":["e",-2,4],"post":[],"tie_start":true,"tie_stop":true},{"accidental":null,"drum":null,"key":67,"let_ring":false,"pitch":["g",0,4],"post":[],"tie_start":false,"tie_stop":false},{"accidental":null,"drum":null,"key":60,"let_ring":false,"pitch":["c",-1,4],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":[4,1]},{"after":[],"beam":null,"dur":"0","flags":[false,false,false,false],"grace":"slashedGrace","heads":[{"accidental":null,"drum":null,"key":70,"let_ring":false,"pitch":["a",3,4],"post":[],"tie_start":false,"tie_stop":false},{"accidental":null,"drum":null,"key":71,"let_ring":false,"pitch":["b",0,4],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":[8,0]},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[],"kind":"mrest","lyrics":{},"measure":0,"onset":"1/4","post":[],"rest_pos":null,"slurs":[],"staff":2,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"2","written":[1,0]},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[],"kind":"rest","lyrics":{},"measure":0,"onset":"1/2","post":[],"rest_pos":["x",0,4],"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/8","flags":[true,false,true,false],"grace":null,"heads":[],"kind":"rest","lyrics":{},"measure":0,"onset":"3/4","post":[],"rest_pos":["f",0,5],"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":"continue","dur":"1/8","flags":[true,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":72,"let_ring":false,"pitch":["c",0,5],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{"1":[[""],"single",false],"2":[["Hal","le"],"begin",true]},"measure":0,"onset":"7/8","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":[3,2],"tm_unit":"3/16","tremolo":null,"tup":[false,false],"voice":"1","written":[16,2]},{"after":[],"beam":null,"dur":"1/8","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":74,"let_ring":false,"pitch":["d",0,5],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":["longa",0]},{"after":[],"beam":null,"dur":"1/8","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":74,"let_ring":false,"pitch":["d",0,5],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"9/8","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":[5,4],"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":["breve",0]},{"after":[],"beam":null,"dur":"1/16","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false},{"accidental":null,"drum":"wbl","key":77,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"5/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"21/16","multirest":false,"number":"1","sounds":[]}],"name":"Piano","percussion":true,"pid":"P1","program":null,"sound":"","staves":1,"unpitched":[]}],"report":{"cue_notes":[2,[0],[]],"let_ring":[1,[0],[]],"lyric_special":[1,[0],[]],"microtone":[2,[0],[]],"notehead":[1,[0],["x"]],"other":[1,[0],["note/bend"]],"percussion_unmapped":[1,[0],["60"]],"tiny_durations":[1,[0],["256th"]]}}"##;
    const NOTATIONS_XML: &str = r##"<score-partwise><part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list>
<part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>16th</type>
<notations><slur type="start"/><slur type="start" number="1"/><slur type="continue"/><slur type="stop" number="2"/>
<tuplet type="start"/><tuplet type="stop"/><glissando type="start"/><slide type="start"/><glissando type="stop"/><tied type="start"/>
<articulations><accent/><strong-accent/><staccato/><tenuto/><detached-legato/><staccatissimo/><spiccato/><other-articulation> espressivo </other-articulation><other-articulation>x</other-articulation><breath-mark/><breath-mark/><caesura/><scoop/></articulations>
<ornaments><trill-mark/><wavy-line type="start"/><mordent/><shake/><delayed-turn/><wavy-line type="stop"/><tremolo>3</tremolo><tremolo type="start">2</tremolo><tremolo type="stop"/><tremolo type="unmeasured"/><accidental-mark>sharp</accidental-mark><haydn/></ornaments>
<technical><up-bow/><harmonic/><fingering>3</fingering><fingering>12</fingering><fingering>  </fingering><fingering>&#x663;</fingering><string>2</string><string>12</string><pluck>p</pluck></technical>
<dynamics><p/><sffz/><other-dynamics> mf </other-dynamics><other-dynamics>molto</other-dynamics><other-dynamics/><wedge/></dynamics>
<fermata>angled</fermata><fermata type="inverted"/><fermata>curlew</fermata><arpeggiate/><non-arpeggiate/><accidental-mark/><other-notation/><footnote/><level/><bracket/>
</notations>
<notations><slur type="stop"/><ornaments><tremolo>x</tremolo></ornaments><dynamics><p/></dynamics></notations></note>
<note><chord/><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><notations><technical><fingering>1</fingering></technical><articulations><accent/><breath-mark/></articulations><fermata/></notations></note>
<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><type>long</type><notations><ornaments><trill-mark/><tremolo>1</tremolo></ornaments></notations></note>
<note><rest/><duration>1</duration><notations><technical><fingering>2</fingering></technical><dynamics><ff/></dynamics></notations></note>
</measure></part></score-partwise>"##;
    const NOTATIONS_EXPECTED: &str = r##"{"groups":[],"parts":[{"abbrev":"","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[{"name":"breathe","type":"command"},{"name":"caesura","type":"command"}],"beam":null,"dur":"1/4","flags":[false,true,false,true],"grace":null,"heads":[{"accidental":null,"drum":null,"key":72,"let_ring":false,"pitch":["c",0,5],"post":[{"kind":"fingering","value":3},{"kind":"string_number","value":2}],"tie_start":true,"tie_stop":false},{"accidental":null,"drum":null,"key":76,"let_ring":false,"pitch":["e",0,5],"post":[{"kind":"fingering","value":1}],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[{"kind":"command","name":"glissando"},{"kind":"articulation","name":"accent"},{"kind":"articulation","name":"marcato"},{"kind":"articulation","name":"staccato"},{"kind":"articulation","name":"tenuto"},{"kind":"articulation","name":"portato"},{"kind":"articulation","name":"staccatissimo"},{"kind":"articulation","name":"espressivo"},{"kind":"command","name":"startTrillSpan"},{"kind":"articulation","name":"mordent"},{"kind":"articulation","name":"prall"},{"kind":"articulation","name":"turn"},{"kind":"articulation","name":"upbow"},{"kind":"articulation","name":"flageolet"},{"kind":"dynamic","value":"p"},{"dir":"down","kind":"markup","lily":"\\markup { \\dynamic sffz }"},{"kind":"dynamic","value":"mf"},{"dir":"down","kind":"text","text":"molto"},{"kind":"articulation","name":"shortfermata"},{"dir":"down","kind":"articulation","name":"fermata"},{"kind":"articulation","name":"fermata"},{"kind":"command","name":"arpeggio"}],"rest_pos":null,"slurs":[["start","1"],["stop","2"],["stop","1"]],"staff":1,"tm":null,"tm_unit":null,"tremolo":5,"tup":[true,true],"voice":"1","written":[16,0]},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":72,"let_ring":false,"pitch":["c",0,5],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/4","post":[{"kind":"articulation","name":"trill"}],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":3,"tup":[false,false],"voice":"1","written":["longa",0]},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[],"kind":"rest","lyrics":{},"measure":0,"onset":"1/2","post":[{"kind":"dynamic","value":"ff"}],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"3/4","multirest":false,"number":"1","sounds":[]}],"name":"Violin","percussion":false,"pid":"P1","program":null,"sound":"","staves":1,"unpitched":[]}],"report":{"accidental_mark":[2,[0],[]],"articulation":[2,[0],["other-articulation","scoop"]],"dynamic":[1,[0],["wedge"]],"fingering_text":[2,[0],["12","٣"]],"non_arpeggiate":[1,[0],[]],"ornament":[2,[0],["tremolo unmeasured","haydn"]],"ornament_simplified":[2,[0],["shake","delayed-turn"]],"other":[1,[0],["notations/bracket"]],"other_notation":[1,[0],[]],"technical":[1,[0],["pluck"]],"tremolo_two_note":[1,[0],[]]}}"##;
    const DRUMS_XML: &str = r##"<score-partwise><part-list>
<score-part id="P1"><part-name>Kit</part-name>
<midi-instrument id="I36"><midi-unpitched>37</midi-unpitched></midi-instrument>
<midi-instrument id="I99"><midi-unpitched>100</midi-unpitched></midi-instrument></score-part>
<score-part id="P2"><part-name>Snare</part-name><midi-instrument id="S"><midi-unpitched>39</midi-unpitched></midi-instrument></score-part>
<score-part id="P3"><part-name>Perc</part-name></score-part>
</part-list>
<part id="P1"><measure><attributes><staff-details><staff-lines>1</staff-lines></staff-details></attributes>
<note><unpitched><display-step>F</display-step><display-octave>4</display-octave></unpitched><duration>1</duration><instrument id="I36"/><notehead>x</notehead></note>
<note><unpitched/><duration>1</duration><instrument id="I99"/></note>
<note><unpitched/><duration>1</duration><instrument id="none"/></note>
<note><pitch><step>D</step><octave>2</octave></pitch><duration>1</duration></note></measure></part>
<part id="P2"><measure><note><unpitched/><duration>1</duration><instrument id="other"/></note>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure></part>
<part id="P3"><measure><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
<note><unpitched><display-step>Q</display-step><display-octave>x</display-octave></unpitched><duration>1</duration></note>
<note><pitch><step>B</step><octave>1</octave></pitch><duration>1</duration></note>
<note><pitch><step>A</step><octave>9</octave></pitch><duration>1</duration></note></measure></part>
</score-partwise>"##;
    const DRUMS_EXPECTED: &str = r##"{"groups":[],"parts":[{"abbrev":"","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"bd","key":36,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/2","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"3/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"1","multirest":false,"number":"1","sounds":[]}],"name":"Kit","percussion":true,"pid":"P1","program":null,"sound":"","staves":1,"unpitched":[["I36",36],["I99",99]]},{"abbrev":"","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"1/2","multirest":false,"number":"1","sounds":[]}],"name":"Snare","percussion":true,"pid":"P2","program":null,"sound":"","staves":1,"unpitched":[["S",38]]},{"abbrev":"","measures":[{"attrs":[],"barlines":[],"dirs":[],"events":[{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":null,"key":60,"let_ring":false,"pitch":["c",0,4],"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"0","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"bda","key":35,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"1/2","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null},{"after":[],"beam":null,"dur":"1/4","flags":[false,false,false,false],"grace":null,"heads":[{"accidental":null,"drum":"sn","key":38,"let_ring":false,"pitch":null,"post":[],"tie_start":false,"tie_stop":false}],"kind":"note","lyrics":{},"measure":0,"onset":"3/4","post":[],"rest_pos":null,"slurs":[],"staff":1,"tm":null,"tm_unit":null,"tremolo":null,"tup":[false,false],"voice":"1","written":null}],"harmonies":[],"implicit":false,"length":"1","multirest":false,"number":"1","sounds":[]}],"name":"Perc","percussion":true,"pid":"P3","program":null,"sound":"","staves":1,"unpitched":[]}],"report":{"percussion_unmapped":[4,[0],["99","60","129"]]}}"##;
}
