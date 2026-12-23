//! Post-events (`-.`, `\p`, `\<`, `(`, `~`, `^"text"` ...) turned into notations and
//! directions, with the per-voice state of open slurs, hairpins and spanners.

use ariolos_score::model::{Dir, FingeringValue, Post, SlurSide};

use crate::q::Q;
use crate::text;
use crate::timeline::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Open {
    /// `niente`: the hairpin dies away to nothing (a circled tip at its stop).
    Wedge {
        niente: bool,
    },
    Dashes,
}

/// An open text span: its text, the text at its end, and its side.
pub type OpenSpan = (Vec<TextRun>, Option<Vec<TextRun>>, Option<&'static str>);

/// The texts at the start and the end of a text span.
#[derive(Debug, Default, Clone)]
pub struct SpanTexts {
    pub left: Option<Vec<TextRun>>,
    pub right: Option<Vec<TextRun>>,
}

impl SpanTexts {
    pub fn set(&mut self, right: bool, runs: Vec<TextRun>) {
        let bound = if right {
            &mut self.right
        } else {
            &mut self.left
        };
        *bound = Some(runs);
    }
}

/// One LilyPond Voice context: each `<< .. \\ .. >>` branch engraves in a context of its own,
/// so the walker keeps one of these per context (`Walker::sim`).
#[derive(Default, Clone)]
pub struct VoiceContext {
    /// Tells the contexts apart (`DynEntry::ctx`).
    pub id: usize,
    /// The slur and the phrasing slur LilyPond engraves, by their numbers (see
    /// `engrave_open`).
    pub slur: Option<u32>,
    pub phrasing: Option<u32>,
    /// Open slurs with a spanner id (`\=1(`, `\=1\(`): (phrasing, id, number).
    pub ids: Vec<(bool, String, u32)>,
}

/// Engraving: a dynamic, hairpin, text crescendo, `\!` or text span as the Voice context
/// receives it. The walk logs them unpaired (their directions carry `DirEv::tag`); once it is
/// done, `dynamics::engrave` ends, joins and drops them per context in time order, as
/// LilyPond's Dynamic_engraver, Dynamic_align_engraver and Text_spanner_engraver do.
#[derive(Debug, Clone)]
pub struct DynEntry {
    /// The Voice context (`VoiceContext::id`).
    pub ctx: usize,
    pub moment: (Q, usize),
    pub role: DynRole,
    /// The post-event's own side (`^`, `_`).
    pub explicit: Option<Dir>,
    /// The side of a dynamic line started here: `\dynamicUp` / `\dynamicDown`, else below.
    pub line_dir: Dir,
}

#[derive(Debug, Clone)]
pub enum DynRole {
    /// A hairpin or text crescendo starts, with the direction that ends it.
    Start(DirKind),
    /// The words of the text crescendo whose start is this voice's entry `.0`.
    Words(usize),
    /// `\!`.
    End,
    Dynamic,
    /// `\startTextSpan`, with the directions its end writes.
    SpanStart(Vec<DirEv>),
    /// `\stopTextSpan`.
    SpanEnd,
}

/// A slur or phrasing slur post-event as [`apply`] read it: the anchor of the event it is on
/// (`Event::src`), its kind and side, and its number in the event's marks. The analysis of
/// which slurs LilyPond engraves (`crate::slur_reads`) finds each read's mark by them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlurRead {
    pub src: Option<usize>,
    pub phrasing: bool,
    pub side: Side,
    pub n: u32,
}

#[derive(Default)]
pub struct PostState {
    pub open_slurs: Vec<u32>,
    pub open_phrasing: Vec<u32>,
    /// Every slur and phrasing slur post-event read, in order.
    pub slur_reads: Vec<SlurRead>,
    /// The Voice context being walked: its id and the slurs LilyPond engraves in it.
    pub engraved: VoiceContext,
    /// Numbers of slurs with a spanner id open in a Voice context that waits (the outer one
    /// during a branch, a branch's until it goes on): no other slur takes them.
    pub parked: Vec<u32>,
    pub hairpin: Option<Open>,
    /// The open hairpin or text crescendo started on the event being applied.
    pub hairpin_here: bool,
    /// The directions as LilyPond engraves them (the MusicXML walk), not as the playback reads
    /// them: hairpins, dynamics, text crescendos and text spans are logged for
    /// `dynamics::engrave` (`DynEntry`), pedals of a sloppy source differ (`pedal`).
    pub engrave: bool,
    /// The exporter voice this state belongs to.
    pub voice: VoiceId,
    /// The moment being applied: the onset, and for a grace note a key of its own (LilyPond
    /// gives each grace note its own moment).
    pub moment: (Q, usize),
    /// Engraving: this voice's dynamics, hairpins and text spans (`DynEntry`).
    pub dyn_log: Vec<DynEntry>,
    pub ottava: Option<u32>,
    pub gliss_open: bool,
    /// Texts of `\override TextSpanner.bound-details.left.text` (and `.right.text`), of a
    /// `\once` override (the next span only), and of the open text span with its side.
    pub span_text: SpanTexts,
    pub span_once: SpanTexts,
    pub span_open: Option<OpenSpan>,
    /// `\textSpannerUp` / `\textSpannerDown`: the side of text spans.
    pub span_dir: Option<Dir>,
    /// `\dynamicUp` / `\dynamicDown`: the side of dynamics, hairpins and text crescendos.
    pub dynamic_dir: Option<Dir>,
    pub marks: MarkState,
}

/// Context properties and open spanners of the marks: circled hairpin tips, text
/// crescendos, pedal styles, arpeggio style, trill spans and note heads.
#[derive(Default, Clone)]
pub struct MarkState {
    /// `\override Hairpin.circled-tip = ##t`, and a `\once` one for the next moment only.
    pub circled_tip: bool,
    pub circled_once: bool,
    /// `crescendoSpanner = #'text` / `decrescendoSpanner = #'text` (`\crescTextCresc` ..):
    /// `\<` / `\>` print these words with dashes instead of a hairpin.
    pub cresc_text: Option<Vec<TextRun>>,
    pub decresc_text: Option<Vec<TextRun>>,
    /// `crescendoText` / `decrescendoText` set without a text spanner (yet).
    pub cresc_words: Option<Vec<TextRun>>,
    pub decresc_words: Option<Vec<TextRun>>,
    /// `pedalSustainStyle`.
    pub sustain_style: PedalStyle,
    /// `pedalSostenutoStyle` and `pedalUnaCordaStyle`; `None`: LilyPond's defaults (mixed
    /// and text).
    pub sostenuto_style: Option<PedalStyle>,
    pub una_corda_style: Option<PedalStyle>,
    pub arpeggio: ArpeggioStyle,
    pub trill_open: bool,
    /// Note head of `\palmMuteOn`, `\deadNotesOn` .., and of `\deadNote` for one note.
    pub notehead: Option<Notehead>,
    pub notehead_once: Option<Notehead>,
    /// `\improvisationOn`: accidentals are not printed.
    pub improvisation: bool,
    /// `\omit Accidental` (or `\hide`, `stencil = ##f`): accidentals are not printed; the
    /// `\once` form for the next note or chord.
    pub hide_accidental: bool,
    pub hide_accidental_once: bool,
    /// `\parenthesize` before the next note or chord.
    pub parens_once: bool,
    /// `melismaBusyProperties` (lyric alignment).
    pub melisma_busy: MelismaBusy,
    /// `\melisma` .. `\melismaEnd` (`melismaBusy`).
    pub melisma: bool,
}

impl PostState {
    /// The lowest slur number no open slur uses.
    pub fn alloc_slur(&self) -> u32 {
        (1..)
            .find(|n| {
                !self.open_slurs.contains(n)
                    && !self.open_phrasing.contains(n)
                    && !self.engraved.ids.iter().any(|(_, _, m)| m == n)
                    && !self.parked.contains(n)
            })
            .unwrap_or(1)
    }

    /// Engraving: logs a direction of the dynamics (`DynEntry`) and tags it.
    fn logged(&mut self, mut d: DirEv, role: DynRole, explicit: Option<Dir>) -> DirEv {
        d.tag = Some((self.voice, self.dyn_log.len()));
        self.dyn_log.push(DynEntry {
            ctx: self.engraved.id,
            moment: self.moment,
            role,
            explicit,
            line_dir: self.dynamic_dir.unwrap_or(Dir::Down),
        });
        d
    }

    /// Placement of a dynamic or hairpin: its own direction, else `\dynamicUp` /
    /// `\dynamicDown`, else below.
    fn dynamic_placement(&self, d: &Option<Dir>) -> Option<&'static str> {
        placement(&(*d).or(self.dynamic_dir), "below")
    }

    fn close_hairpin(&mut self, dirs: &mut Vec<DirEv>) {
        if let Some(k) = stop_kind(self.hairpin.take()) {
            dirs.push(dir(k, None));
        }
    }

    /// Opens a hairpin; a circled tip goes to its narrow end: the start of a crescendo, the
    /// stop of a diminuendo.
    fn open_wedge(&mut self, ty: &'static str, place: Option<&'static str>, dirs: &mut Vec<DirEv>) {
        let circled = self.marks.circled_tip || self.marks.circled_once;
        self.marks.circled_once = false;
        dirs.push(dir(
            DirKind::Wedge {
                ty,
                niente: circled && ty == "crescendo",
                number: 1,
            },
            place,
        ));
        self.hairpin = Some(Open::Wedge {
            niente: circled && ty == "diminuendo",
        });
        self.hairpin_here = true;
    }
}

/// The direction that ends an open hairpin or text crescendo.
pub fn stop_kind(open: Option<Open>) -> Option<DirKind> {
    match open? {
        Open::Wedge { niente } => Some(DirKind::Wedge {
            ty: "stop",
            niente,
            number: 1,
        }),
        Open::Dashes => Some(DirKind::Dashes(Side::Stop)),
    }
}

fn dir(kind: DirKind, placement: Option<&'static str>) -> DirEv {
    DirEv {
        kind,
        placement,
        src: None,
        tag: None,
    }
}

fn placement(d: &Option<Dir>, default: &'static str) -> Option<&'static str> {
    Some(match d {
        Some(Dir::Up) => "above",
        Some(Dir::Down) => "below",
        None => default,
    })
}

/// What a fingering writes.
pub fn fingering_text(value: &FingeringValue) -> String {
    match value {
        FingeringValue::Number(n) => n.to_string(),
        FingeringValue::Text(s) => s.clone(),
    }
}

pub fn is_dynamic(name: &str) -> bool {
    matches!(
        name,
        "ppppp"
            | "pppp"
            | "ppp"
            | "pp"
            | "p"
            | "mp"
            | "mf"
            | "f"
            | "ff"
            | "fff"
            | "ffff"
            | "fffff"
            | "fp"
            | "sf"
            | "sff"
            | "sp"
            | "spp"
            | "sfz"
            | "rfz"
            | "fz"
            | "sfp"
            | "sfpp"
            | "rf"
            | "n"
            | "pf"
            | "sffz"
    )
}

/// Dynamics MusicXML 3.0 names as elements; others are written as `<other-dynamics>`.
pub fn dynamic_element(name: &str) -> Option<&'static str> {
    Some(match name {
        "p" => "p",
        "pp" => "pp",
        "ppp" => "ppp",
        "pppp" => "pppp",
        "ppppp" => "ppppp",
        "pppppp" => "pppppp",
        "f" => "f",
        "ff" => "ff",
        "fff" => "fff",
        "ffff" => "ffff",
        "fffff" => "fffff",
        "ffffff" => "ffffff",
        "mp" => "mp",
        "mf" => "mf",
        "sf" => "sf",
        "sfp" => "sfp",
        "sfpp" => "sfpp",
        "fp" => "fp",
        "rf" => "rf",
        "rfz" => "rfz",
        "sfz" => "sfz",
        "sffz" => "sffz",
        "fz" => "fz",
        _ => return None,
    })
}

/// A script or command post-event as a notation mark.
fn script(name: &str, d: &Option<Dir>) -> Option<Mark> {
    Some(match name {
        "staccato" => Mark::Articulation("staccato"),
        "accent" | "sforzato" => Mark::Articulation("accent"),
        "tenuto" => Mark::Articulation("tenuto"),
        "marcato" => Mark::Articulation("strong-accent"),
        "staccatissimo" => Mark::Articulation("staccatissimo"),
        "portato" => Mark::Articulation("detached-legato"),
        "espressivo" | "accentus" | "ictus" | "circulus" | "semicirculus"
        | "signumcongruentiae" => Mark::OtherArticulation(name.to_string()),
        "stopped" => Mark::Technical("stopped"),
        "upbow" => Mark::Technical("up-bow"),
        "downbow" => Mark::Technical("down-bow"),
        "open" => Mark::Technical("open-string"),
        "flageolet" => Mark::Technical("harmonic"),
        "thumb" => Mark::Technical("thumb-position"),
        "snappizzicato" => Mark::Technical("snap-pizzicato"),
        "lheel" | "rheel" => Mark::Technical("heel"),
        "ltoe" | "rtoe" => Mark::Technical("toe"),
        // MusicXML 3.0 shapes; \verylongfermata and the Henze signs are the normal sign
        // here (their 4.0 shapes are not written yet).
        "fermata" | "verylongfermata" | "henzeshortfermata" | "henzelongfermata"
        | "veryshortfermata" => Mark::Fermata(*d, ""),
        "shortfermata" => Mark::Fermata(*d, "angled"),
        "longfermata" => Mark::Fermata(*d, "square"),
        "trill" => Mark::Ornament("trill-mark"),
        "prall" | "mordent" | "prallprall" | "prallmordent" | "upprall" | "downprall"
        | "lineprall" | "pralldown" | "prallup" | "upmordent" | "downmordent" => mordent(name),
        "turn" => Mark::Ornament("turn"),
        "reverseturn" => Mark::Ornament("inverted-turn"),
        // The style comes from the voice's state (`apply`).
        "arpeggio" => Mark::Arpeggiate(Arpeggio {
            style: ArpeggioStyle::Normal,
            per_staff: false,
        }),
        _ => return None,
    })
}

/// The mordent family as MusicXML's mordent (`\mordent`) and inverted mordent (`\prall`):
/// the compound signs are long, with the hook or line before (approach) or after
/// (departure) the sign.
fn mordent(name: &str) -> Mark {
    let (inverted, long, approach, departure) = match name {
        "prall" => (true, false, None, None),
        "mordent" => (false, false, None, None),
        "prallprall" => (true, true, None, None),
        "prallmordent" => (false, true, None, None),
        "upprall" => (true, true, Some("below"), None),
        "downprall" | "lineprall" => (true, true, Some("above"), None),
        "prallup" => (true, true, None, Some("above")),
        "pralldown" => (true, true, None, Some("below")),
        "upmordent" => (false, true, Some("below"), None),
        _ => (false, true, Some("above"), None),
    };
    Mark::Mordent {
        inverted,
        long,
        approach,
        departure,
    }
}

/// The moment key of an event (`PostState::moment`).
pub fn moment_of(ev: &Event) -> (Q, usize) {
    let grace = match (&ev.grace, ev.src) {
        (None, _) => 0,
        (Some(_), Some(src)) => src.saturating_add(2),
        (Some(_), None) => 1,
    };
    (ev.onset, grace)
}

/// `\stopTextSpan` at a moment ends the open text span before a `\startTextSpan` there starts
/// one, whatever their order (LilyPond's Text_spanner_engraver).
fn is_text_span_stop(p: &Post) -> bool {
    matches!(p, Post::Articulation { name, .. } | Post::Command { name, .. } if name == "stopTextSpan")
}

/// A slur post-event: its kind (phrasing, spanner id) and whether it opens.
fn slur_side(p: &Post) -> Option<((bool, Option<String>), bool)> {
    match p {
        Post::Slur { value, .. } => Some(((false, None), *value == SlurSide::Open)),
        Post::PhrasingSlur { value, .. } => Some(((true, None), *value == SlurSide::Open)),
        Post::Verbatim { lily } => spanner_id_slur(lily)
            .map(|(phrasing, id, side)| ((phrasing, Some(id)), side == SlurSide::Open)),
        _ => None,
    }
}

/// The indices of a note's post-events in the order LilyPond's engravers take them at its
/// moment: the end of a text span before a start, and of a slur before a start of its kind
/// (`e'()` ends the open slur and starts the next).
pub fn engrave_order(posts: &[Post]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..posts.len())
        .filter(|&i| is_text_span_stop(&posts[i]))
        .chain((0..posts.len()).filter(|&i| !is_text_span_stop(&posts[i])))
        .collect();
    for k in 0..out.len() {
        let Some((kind, false)) = slur_side(&posts[out[k]]) else {
            continue;
        };
        let open = Some((kind, true));
        if let Some(j) = out[..k].iter().position(|&i| slur_side(&posts[i]) == open) {
            let p = out.remove(k);
            out.insert(j, p);
        }
    }
    out
}

pub fn apply(ev: &mut Event, posts: &[Post], st: &mut PostState) {
    st.hairpin_here = false;
    st.moment = moment_of(ev);
    // The marks follow the written order where the playback reads them (`engrave` off); the
    // slurs LilyPond engraves follow its own order in every walk (see `engrave_open`).
    let lily = engrave_order(posts);
    let ordered: Vec<usize> = if st.engrave {
        lily.clone()
    } else {
        (0..posts.len()).collect()
    };
    // Each slur post-event's number in the marks, by its index.
    let mut numbers: Vec<Option<u32>> = vec![None; posts.len()];
    for i in ordered {
        let p = &posts[i];
        match p {
            Post::Tie { .. } => ev.tie_post = true,
            Post::Slur { value, .. } => {
                let n = match value {
                    SlurSide::Open => {
                        let n = st.alloc_slur();
                        st.open_slurs.push(n);
                        ev.marks.push(Mark::Slur(Side::Start, n));
                        ev.slur_open = true;
                        n
                    }
                    SlurSide::Close => {
                        let n = st.open_slurs.pop().unwrap_or(1);
                        ev.marks.push(Mark::Slur(Side::Stop, n));
                        ev.slur_close = true;
                        n
                    }
                };
                numbers[i] = Some(n);
                st.slur_reads.push(slur_read(ev, false, value, n));
            }
            Post::PhrasingSlur { value, .. } => {
                let n = match value {
                    SlurSide::Open => {
                        let n = st.alloc_slur();
                        st.open_phrasing.push(n);
                        ev.marks.push(Mark::Slur(Side::Start, n));
                        n
                    }
                    SlurSide::Close => {
                        let n = st.open_phrasing.pop().unwrap_or(1);
                        ev.marks.push(Mark::Slur(Side::Stop, n));
                        n
                    }
                };
                numbers[i] = Some(n);
                st.slur_reads.push(slur_read(ev, true, value, n));
            }
            Post::Beam { value } => {
                ev.manual_beam = Some(match value {
                    ariolos_score::model::BeamSide::Open => Side::Start,
                    ariolos_score::model::BeamSide::Close => Side::Stop,
                });
            }
            Post::Dynamic { value, dir: d } => dynamic(value, d, st, &mut ev.dirs),
            Post::Hairpin { value, dir: d } => {
                hairpin(value, d, st, &mut ev.dirs, &mut ev.dirs_after)
            }
            Post::Articulation { name, dir: d } | Post::Command { name, dir: d } => {
                command(name, d, ev, st);
            }
            Post::Fingering { value, dir: d } => {
                ev.marks.push(Mark::Fingering(fingering_text(value), *d))
            }
            Post::StringNumber { value } => ev.marks.push(Mark::StringNumber(*value)),
            Post::Text { text, dir: d } => ev.dirs.push(dir(
                DirKind::Words(vec![TextRun {
                    text: text.clone(),
                    italic: false,
                    bold: false,
                }]),
                placement(d, "below"),
            )),
            Post::Markup { lily, dir: d } => {
                if let Some(f) = text::markup_fingering(lily) {
                    ev.marks.push(Mark::Fingering(f, *d));
                    continue;
                }
                let (runs, glyphs) = text::markup_runs(lily);
                // `_\markup { \musicglyph "pedal.Ped" }` and `"pedal.*"`: a pedal mark.
                if glyphs.iter().any(|g| g == "pedal.Ped") {
                    ev.dirs.push(dir(
                        sustain(PedalAction::Down, PedalStyle::Text),
                        Some("below"),
                    ));
                } else if glyphs.iter().any(|g| g == "pedal.*") {
                    ev.dirs.push(dir(
                        sustain(PedalAction::Up, PedalStyle::Text),
                        Some("below"),
                    ));
                } else if let Some((parts, editorial)) = text::markup_dynamics(lily) {
                    ev.dirs.push(dir(
                        DirKind::DynamicText { parts, editorial },
                        placement(d, "below"),
                    ));
                } else if glyphs.iter().any(|g| g.contains("segno")) {
                    ev.dirs.push(dir(DirKind::Segno, Some("above")));
                } else if glyphs.iter().any(|g| g.contains("coda")) {
                    ev.dirs.push(dir(DirKind::Coda, Some("above")));
                } else if !runs.is_empty() {
                    ev.dirs
                        .push(dir(DirKind::Words(runs), placement(d, "below")));
                }
            }
            Post::Verbatim { lily } => {
                if let Some((phrasing, id, side)) = spanner_id_slur(lily) {
                    id_slur(phrasing, &id, side, ev, st);
                }
            }
        }
    }
    for i in lily {
        let open = match &posts[i] {
            Post::Slur { value, .. } => Some((&mut st.engraved.slur, value)),
            Post::PhrasingSlur { value, .. } => Some((&mut st.engraved.phrasing, value)),
            _ => None,
        };
        if let (Some((open, value)), Some(n)) = (open, numbers[i]) {
            match value {
                SlurSide::Open => engrave_open(open, n, ev),
                SlurSide::Close => engrave_close(open, n, ev),
            }
        }
    }
}

fn slur_read(ev: &Event, phrasing: bool, value: &SlurSide, n: u32) -> SlurRead {
    SlurRead {
        src: ev.src,
        phrasing,
        side: match value {
            SlurSide::Open => Side::Start,
            SlurSide::Close => Side::Stop,
        },
        n,
    }
}

/// A slur with a spanner id, `\=1(`, `\="a"(` or `\=#'a\)`: (phrasing, id, side). The id is
/// a non-negative integer or a symbol, written as a string or `#'name` (`"a"` and `#'a` are one
/// id); symbols are kept as `'name`.
pub fn spanner_id_slur(lily: &str) -> Option<(bool, String, SlurSide)> {
    let rest = lily.strip_prefix("\\=")?;
    let (id, tail) = if let Some(r) = rest.strip_prefix('"') {
        let end = r.find('"')?;
        (format!("'{}", &r[..end]), &r[end + 1..])
    } else if let Some(r) = rest.strip_prefix("#'") {
        let end = r.find(['(', ')', '\\']).unwrap_or(r.len());
        (format!("'{}", &r[..end]), &r[end..])
    } else {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (n, tail) = rest.split_at(digits);
        (n.parse::<u64>().ok()?.to_string(), tail)
    };
    if id == "'" {
        return None;
    }
    let (phrasing, side) = match tail {
        "(" => (false, SlurSide::Open),
        ")" => (false, SlurSide::Close),
        "\\(" => (true, SlurSide::Open),
        "\\)" => (true, SlurSide::Close),
        _ => return None,
    };
    Some((phrasing, id, side))
}

/// A slur with a spanner id: LilyPond's Slur_engraver keeps one slur per id beside the one
/// without, so slurs with different ids can overlap. A second `(` of an open id is ignored
/// ("already have slur"), a `)` of an id that is not open too ("cannot end slur"); the
/// playback reads them alike.
fn id_slur(phrasing: bool, id: &str, side: SlurSide, ev: &mut Event, st: &mut PostState) {
    let open = st
        .engraved
        .ids
        .iter()
        .position(|(p, i, _)| *p == phrasing && i == id);
    match (side, open) {
        (SlurSide::Open, None) => {
            let n = st.alloc_slur();
            st.engraved.ids.push((phrasing, id.to_string(), n));
            ev.marks.push(Mark::Slur(Side::Start, n));
            if !phrasing {
                ev.slur_open = true;
            }
        }
        (SlurSide::Close, Some(k)) => {
            let (_, _, n) = st.engraved.ids.remove(k);
            ev.marks.push(Mark::Slur(Side::Stop, n));
            if !phrasing {
                ev.slur_close = true;
            }
        }
        _ => {}
    }
}

/// LilyPond engraves one slur (and one phrasing slur) per voice at a time: a `(` while one
/// is open is ignored ("already have slur") and the next `)` ends the open one; a `)` with
/// none open is ignored ("cannot end slur"). At one moment it takes a `)` before a `(` of its
/// kind, whatever their written order, in every walk. The marks keep every `(` and `)` as the
/// playback reads them; where the engraving differs, `slur_fixes` says how (the MusicXML
/// applies it, `layout::engrave_slurs`; the import's checks read it too).
fn engrave_open(open: &mut Option<u32>, n: u32, ev: &mut Event) {
    if open.is_some() {
        ev.slur_fixes.push((Side::Start, n, None));
    } else {
        *open = Some(n);
    }
}

fn engrave_close(open: &mut Option<u32>, n: u32, ev: &mut Event) {
    match open.take() {
        Some(m) if m == n => {}
        Some(m) => ev.slur_fixes.push((Side::Stop, n, Some(m))),
        None => ev.slur_fixes.push((Side::Stop, n, None)),
    }
}

/// An absolute dynamic ends the open hairpin as played; the engraving logs it.
fn dynamic(value: &str, d: &Option<Dir>, st: &mut PostState, dirs: &mut Vec<DirEv>) {
    let place = st.dynamic_placement(d);
    let mark = dir(DirKind::Dynamic(value.to_string()), place);
    if st.engrave {
        let mark = st.logged(mark, DynRole::Dynamic, *d);
        dirs.push(mark);
        return;
    }
    st.close_hairpin(dirs);
    dirs.push(mark);
}

/// The words of `\cresc`, `\dim` and `\decresc`.
fn cresc_words(value: &str) -> Option<Vec<TextRun>> {
    let word = match value {
        "cresc" => "cresc.",
        "dim" => "dim.",
        "decresc" => "decresc.",
        _ => return None,
    };
    Some(vec![TextRun {
        text: word.to_string(),
        italic: true,
        bold: false,
    }])
}

/// Engraving: a hairpin, text crescendo or `\!` logged unpaired (`DynEntry`); a `\!` is a
/// hairpin stop until `dynamics::engrave` knows what it ends, if anything.
fn engrave_hairpin(value: &str, d: &Option<Dir>, st: &mut PostState, dirs: &mut Vec<DirEv>) {
    let place = st.dynamic_placement(d);
    let text = match value {
        "<" | "cr" => st.marks.cresc_text.clone(),
        ">" | "decr" => st.marks.decresc_text.clone(),
        _ => cresc_words(value),
    };
    let wedge = match value {
        "<" | "cr" => Some("crescendo"),
        ">" | "decr" => Some("diminuendo"),
        _ => None,
    };
    if let Some(words) = text {
        let stop = DirKind::Dashes(Side::Stop);
        let start = st.logged(
            dir(DirKind::Dashes(Side::Start), place),
            DynRole::Start(stop),
            *d,
        );
        let k = st.dyn_log.len() - 1;
        dirs.push(start);
        let words = st.logged(dir(DirKind::Words(words), place), DynRole::Words(k), *d);
        dirs.push(words);
    } else if let Some(ty) = wedge {
        // A circled tip goes to the narrow end: the start of a crescendo, the stop of a
        // diminuendo.
        let circled = st.marks.circled_tip || st.marks.circled_once;
        st.marks.circled_once = false;
        let start = DirKind::Wedge {
            ty,
            niente: circled && ty == "crescendo",
            number: 1,
        };
        let stop = DirKind::Wedge {
            ty: "stop",
            niente: circled && ty == "diminuendo",
            number: 1,
        };
        let start = st.logged(dir(start, place), DynRole::Start(stop), *d);
        dirs.push(start);
    } else {
        let stop = DirKind::Wedge {
            ty: "stop",
            niente: false,
            number: 1,
        };
        let end = st.logged(dir(stop, None), DynRole::End, *d);
        dirs.push(end);
    }
}

fn hairpin(
    value: &str,
    d: &Option<Dir>,
    st: &mut PostState,
    dirs: &mut Vec<DirEv>,
    after: &mut Vec<DirEv>,
) {
    if st.engrave {
        engrave_hairpin(value, d, st, dirs);
        return;
    }
    let place = st.dynamic_placement(d);
    // `crescendoSpanner = #'text`: `\<` prints the crescendo text with dashes.
    let spanner = match value {
        "<" | "cr" => st.marks.cresc_text.clone(),
        ">" | "decr" => st.marks.decresc_text.clone(),
        _ => None,
    };
    match (value, spanner) {
        ("<" | "cr" | ">" | "decr", Some(words)) => {
            st.close_hairpin(dirs);
            text_crescendo(words, place, st, dirs);
        }
        ("<" | "cr", None) => {
            st.close_hairpin(dirs);
            st.open_wedge("crescendo", place, dirs);
        }
        (">" | "decr", None) => {
            st.close_hairpin(dirs);
            st.open_wedge("diminuendo", place, dirs);
        }
        ("cresc" | "dim" | "decresc", _) => {
            st.close_hairpin(dirs);
            let words = cresc_words(value).unwrap_or_default();
            text_crescendo(words, place, st, dirs);
        }
        // As played, `\!` on the note its hairpin starts on ends it where the note ends (the
        // engraving ignores it, `dynamics::engrave`).
        ("!", _) if st.hairpin_here => st.close_hairpin(after),
        _ => st.close_hairpin(dirs),
    }
}

/// The words print under the note and the dashes start with them, both at its onset.
fn text_crescendo(
    words: Vec<TextRun>,
    place: Option<&'static str>,
    st: &mut PostState,
    dirs: &mut Vec<DirEv>,
) {
    dirs.push(dir(DirKind::Dashes(Side::Start), place));
    dirs.push(dir(DirKind::Words(words), place));
    st.hairpin = Some(Open::Dashes);
    st.hairpin_here = true;
}

fn sustain(action: PedalAction, style: PedalStyle) -> DirKind {
    DirKind::Pedal(PedalMark {
        pedal: Pedal::Sustain,
        action,
        style,
    })
}

/// A pedal press or release in the style in force. A press right after a release of the
/// same pedal on the same note is one change mark where the printed form has one: a notch
/// in a bracket line, and the una corda pedal's text style, whose change string is empty.
/// The sostenuto pedal's text and mixed styles keep release and press apart; the engraving
/// prints the mixed style's as one notch (`layout::engrave_pedals`).
fn pedal(pedal: Pedal, action: PedalAction, ev: &mut Event, st: &PostState) {
    let style = match pedal {
        Pedal::Sustain => st.marks.sustain_style,
        Pedal::Sostenuto => st.marks.sostenuto_style.unwrap_or(PedalStyle::Mixed),
        Pedal::UnaCorda => st.marks.una_corda_style.unwrap_or(PedalStyle::Text),
    };
    let merges = match pedal {
        Pedal::Sustain => style != PedalStyle::Text,
        Pedal::Sostenuto => style == PedalStyle::Bracket,
        Pedal::UnaCorda => true,
    };
    if merges && action == PedalAction::Down {
        if let Some(DirKind::Pedal(m)) = ev.dirs.last_mut().map(|d| &mut d.kind) {
            if m.pedal == pedal && m.action == PedalAction::Up {
                m.action = PedalAction::Change;
                return;
            }
        }
    }
    // Engraving: LilyPond releases before it presses at one moment, also for `\sustainOn
    // \sustainOff` written in that order.
    if st.engrave && action == PedalAction::Up {
        let press = ev.dirs.iter().position(|d| {
            matches!(d.kind, DirKind::Pedal(m) if m.pedal == pedal && m.action == PedalAction::Down)
        });
        if let Some(i) = press {
            if merges {
                if let DirKind::Pedal(m) = &mut ev.dirs[i].kind {
                    m.action = PedalAction::Change;
                }
            } else {
                ev.dirs.insert(
                    i,
                    dir(
                        DirKind::Pedal(PedalMark {
                            pedal,
                            action,
                            style,
                        }),
                        Some("below"),
                    ),
                );
            }
            return;
        }
    }
    ev.dirs.push(dir(
        DirKind::Pedal(PedalMark {
            pedal,
            action,
            style,
        }),
        Some("below"),
    ));
}

fn command(name: &str, d: &Option<Dir>, ev: &mut Event, st: &mut PostState) {
    match name {
        "glissando" => ev.marks.push(Mark::Glissando(Side::Start)),
        // A new trill span ends the open one on the same note.
        "startTrillSpan" => {
            ev.trill_dir = *d;
            ev.marks.push(Mark::Ornament("trill-mark"));
            if st.marks.trill_open {
                ev.marks.push(Mark::TrillSpan(Side::Stop));
            }
            ev.marks.push(Mark::TrillSpan(Side::Start));
            st.marks.trill_open = true;
        }
        // A restart already ended the incoming line on this event. An
        // explicit stop written after it refers to that incoming line too.
        "stopTrillSpan"
            if ev.marks.contains(&Mark::TrillSpan(Side::Start))
                && ev.marks.contains(&Mark::TrillSpan(Side::Stop)) => {}
        "stopTrillSpan" => {
            ev.marks.push(Mark::TrillSpan(Side::Stop));
            st.marks.trill_open = false;
        }
        // Without a text LilyPond draws the dashed line alone.
        "startTextSpan" => {
            let once = std::mem::take(&mut st.span_once);
            let words = once
                .left
                .or_else(|| st.span_text.left.clone())
                .unwrap_or_default();
            let end = once.right.or_else(|| st.span_text.right.clone());
            let side = placement(&(*d).or(st.span_dir), "above");
            // Engraving: logged with the directions its end writes (`DynRole::SpanStart`).
            if st.engrave {
                let stop = span_stop(words.clone(), end, side);
                let start = dir(
                    DirKind::TextSpan {
                        side: Side::Start,
                        words,
                    },
                    side,
                );
                let start = st.logged(start, DynRole::SpanStart(stop), *d);
                ev.dirs.push(start);
                return;
            }
            st.span_open = Some((words.clone(), end, side));
            ev.dirs.push(dir(
                DirKind::TextSpan {
                    side: Side::Start,
                    words,
                },
                side,
            ));
        }
        // The right text follows the end of the dashes, in the spanner's italic.
        "stopTextSpan" => {
            if st.engrave {
                let stop = dir(
                    DirKind::TextSpan {
                        side: Side::Stop,
                        words: Vec::new(),
                    },
                    None,
                );
                let stop = st.logged(stop, DynRole::SpanEnd, *d);
                ev.dirs.push(stop);
                return;
            }
            if let Some((words, end, side)) = st.span_open.take() {
                ev.dirs.extend(span_stop(words, end, side));
            }
        }
        // Ends the automatic beam before this note and keeps the note out of any.
        "noBeam" => ev.auto_beam = false,
        "sustainOn" => pedal(Pedal::Sustain, PedalAction::Down, ev, st),
        "sustainOff" => pedal(Pedal::Sustain, PedalAction::Up, ev, st),
        "sostenutoOn" => pedal(Pedal::Sostenuto, PedalAction::Down, ev, st),
        "sostenutoOff" => pedal(Pedal::Sostenuto, PedalAction::Up, ev, st),
        "unaCorda" => pedal(Pedal::UnaCorda, PedalAction::Down, ev, st),
        "treCorde" => pedal(Pedal::UnaCorda, PedalAction::Up, ev, st),
        "laissezVibrer" => {
            if let EvKind::Note(heads) = &mut ev.kind {
                for h in heads {
                    h.let_ring = true;
                    h.let_ring_dir = *d;
                }
            }
        }
        // `\harmonic`: the touched node, a diamond head on each note it applies to.
        "harmonic" => {
            if let EvKind::Note(heads) = &mut ev.kind {
                for h in heads.iter_mut().filter(|h| h.drum.is_none()) {
                    h.harmonic = true;
                }
            }
        }
        "arpeggio" => ev.marks.push(Mark::Arpeggiate(Arpeggio {
            style: st.marks.arpeggio,
            per_staff: false,
        })),
        "cresc" | "dim" | "decresc" => hairpin(name, d, st, &mut ev.dirs, &mut ev.dirs_after),
        "segno" => ev.dirs.push(dir(DirKind::Segno, Some("above"))),
        "coda" | "varcoda" => ev.dirs.push(dir(DirKind::Coda, Some("above"))),
        "breathe" => ev.marks.push(Mark::Breath),
        // A visible incoming half tie. It must not occupy tie_stop before resolve_ties:
        // a real `~` can also end here and must still find this head.
        "repeatTie" => {
            if let EvKind::Note(heads) = &mut ev.kind {
                for h in heads {
                    h.repeat_tie = true;
                    h.repeat_tie_dir = *d;
                }
            }
        }
        n => {
            if let Some(m) = script(n, d) {
                ev.marks.push(m);
            }
        }
    }
}

/// The end of a text span: its stop, and the right text after the dashes, in the spanner's
/// italic.
fn span_stop(
    words: Vec<TextRun>,
    end: Option<Vec<TextRun>>,
    side: Option<&'static str>,
) -> Vec<DirEv> {
    let mut out = vec![dir(
        DirKind::TextSpan {
            side: Side::Stop,
            words,
        },
        None,
    )];
    if let Some(end) = end {
        let runs = end
            .into_iter()
            .map(|r| TextRun { italic: true, ..r })
            .collect();
        out.push(dir(DirKind::Words(runs), side));
    }
    out
}

/// An articulation or ornament (`\turn`, `-.`): a mark that belongs to a note.
pub fn is_note_script(post: &Post) -> bool {
    match post {
        Post::Articulation { name, dir } | Post::Command { name, dir } => {
            script(name, dir).is_some() || matches!(name.as_str(), "harmonic" | "laissezVibrer")
        }
        _ => false,
    }
}

/// A post-event at a moment without a note (`\after`): only directions apply.
pub fn timed_post(post: &Post, at: Q, st: &mut PostState, dirs: &mut Vec<DirEv>) {
    let mut after = Vec::new();
    st.moment = (at, 0);
    match post {
        Post::Hairpin { value, dir: d } => hairpin(value, d, st, dirs, &mut after),
        Post::Dynamic { value, dir: d } => dynamic(value, d, st, dirs),
        _ => {}
    }
    dirs.extend(after);
}
