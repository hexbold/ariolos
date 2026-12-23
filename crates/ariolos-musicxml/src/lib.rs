//! MusicXML 4.0 (partwise) export from the Ariolos score model, with the source map the
//! editor uses to turn rendered notes back into source positions.
//!
//! The exporter interprets the model the way LilyPond does (contexts, variables, bar
//! variables, timing in the Score context), then writes notation consumers do not derive
//! themselves: printed accidentals, automatic beams by meter, explicit voices,
//! backup/forward. Its playback (dynamics, starting tempo, MIDI channels and programs) is
//! the playback MIDI's, from [`playback`]. [`export_source`] runs the whole path from LilyPond
//! text (lexer, parser, exporter).

#![forbid(unsafe_code)]

use std::collections::HashMap;

use ariolos_score::model::{Bar, Item, Score, ScoreEntry, Top};
use ariolos_score::{NoteNames, TextBarMusic};
use serde::Deserialize;
use serde_json::value::RawValue;

mod chordmode;
mod drums;
mod dynamics;
mod error;
mod figures;
mod harmony;
mod identity;
mod interp;
mod layout;
mod lyrics;
pub mod measures;
mod notation;
pub mod playback;
mod posts;
pub mod q;
mod srcmap;
mod text;
pub mod timeline;
mod xml;

pub use error::ExportError;

/// Largest accepted request (model JSON plus source text).
pub const MAX_REQUEST_BYTES: usize = 80 * 1024 * 1024;
/// Largest accepted source text, in bytes.
pub const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
const MAX_ANCHORS: usize = 4_000_000;
const MAX_POINTER_SEGMENTS: usize = 256;

/// The source text a model was parsed from, and the offset (in code points) of each event's
/// head token keyed by the event's JSON pointer in the model.
pub struct Source<'s> {
    pub text: &'s str,
    pub anchors: &'s HashMap<String, usize>,
}

pub struct Export {
    pub musicxml: String,
    pub srcmap: serde_json::Value,
}

/// Exports one score. With a source, the source map carries spans into it. A text-only bar
/// is refused (`unsupported_score`): only [`export_source`] reads its text.
pub fn export(score: &Score, source: Option<&Source>) -> Result<Export, ExportError> {
    export_with(score, source, NoteNames::English, &[])
}

/// The source map of [`export`] alone, without writing the MusicXML.
pub fn source_map(score: &Score, source: &Source) -> Result<serde_json::Value, ExportError> {
    built(score, Some(source), NoteNames::English, &[]).map(|built| built.srcmap)
}

fn export_with(
    score: &Score,
    source: Option<&Source>,
    names: NoteNames,
    text_bars: &[TextBarMusic],
) -> Result<Export, ExportError> {
    let built = built(score, source, names, text_bars)?;
    Ok(Export {
        musicxml: xml::document(&built.root),
        srcmap: built.srcmap,
    })
}

fn built(
    score: &Score,
    source: Option<&Source>,
    names: NoteNames,
    text_bars: &[TextBarMusic],
) -> Result<layout::Built, ExportError> {
    let spans = source.map(|s| srcmap::Spans::new(s.text, names));
    if let Some(sp) = &spans {
        lyrics::refuse_glued_settings(sp.tokens())?;
    }
    let mut addresses = match (source, &spans) {
        (Some(s), Some(sp)) => {
            let mut a = resolve_anchors(score, text_bars, s)?;
            sp.infer_anchors(score, text_bars, &mut a);
            a
        }
        _ => HashMap::new(),
    };
    let modes = chordmode::read(
        score,
        text_bars,
        names,
        spans.as_ref().map(|sp| (sp, &addresses)),
    )?;
    addresses.extend(modes.srcs.iter().map(|(k, v)| (*k, *v)));
    let walker = interp::Walker::new(score, &addresses, names, text_bars)?.with_modes(&modes);
    let (tl, _vstate, extra) = walker.run(score)?;
    let mut built = layout::build(tl, &extra, spans.as_ref(), playback::start_tempo(score))?;
    if let Some(sounds) = identity::sounds(score, source.map(|s| s.text)) {
        identity::apply(&mut built.root, &sounds);
    }
    Ok(built)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request<'r> {
    #[serde(borrow)]
    model: &'r RawValue,
    #[serde(default)]
    source: Option<String>,
    #[serde(default, deserialize_with = "unique_positions")]
    positions: Option<HashMap<String, usize>>,
}

/// `[[pointer, offset], ...]`, the shape `ariolos score parse --full` reports; a pointer may
/// appear once.
fn unique_positions<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<HashMap<String, usize>>, D::Error> {
    struct V;
    impl<'de> serde::de::Visitor<'de> for V {
        type Value = HashMap<String, usize>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of [pointer, offset] pairs")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut out = HashMap::new();
            while let Some((pointer, offset)) = seq.next_element::<(String, u64)>()? {
                let offset = usize::try_from(offset)
                    .map_err(|_| serde::de::Error::custom("offset out of range"))?;
                if out.len() >= MAX_ANCHORS {
                    return Err(serde::de::Error::custom("too many positions"));
                }
                if out.insert(pointer, offset).is_some() {
                    return Err(serde::de::Error::custom("duplicate position"));
                }
            }
            Ok(out)
        }
    }
    d.deserialize_seq(V).map(Some)
}

/// Handles one `{"model", "source"?, "positions"?}` request and returns the
/// `{"musicxml", "srcmap"}` response text.
pub fn export_request(input: &[u8]) -> Result<String, ExportError> {
    if input.len() > MAX_REQUEST_BYTES {
        return Err(ExportError::limit("the request is too large"));
    }
    let text =
        std::str::from_utf8(input).map_err(|_| ExportError::request("the request is not UTF-8"))?;
    let req: Request = serde_json::from_str(text)
        .map_err(|_| ExportError::request("the request is not a valid export request"))?;
    if req.positions.is_some() && req.source.is_none() {
        return Err(ExportError::request("positions need the source text"));
    }
    if req
        .source
        .as_ref()
        .is_some_and(|s| s.len() > MAX_SOURCE_BYTES)
    {
        return Err(ExportError::limit("the source text is too large"));
    }
    let score = Score::from_json(req.model.get())
        .map_err(|_| ExportError::model("the model does not match the score-model schema"))?;
    let empty = HashMap::new();
    let source = req.source.as_deref().map(|t| Source {
        text: t,
        anchors: req.positions.as_ref().unwrap_or(&empty),
    });
    response(&export(&score, source.as_ref())?)
}

fn response(out: &Export) -> Result<String, ExportError> {
    let body = serde_json::json!({"musicxml": out.musicxml, "srcmap": out.srcmap});
    serde_json::to_string(&body)
        .map_err(|_| ExportError::limit("the response could not be written"))
}

/// Why [`export_source`] wrote nothing. `Display` is the parser's `unsupported:<category>` or
/// the exporter's `<code>: <message>`; neither quotes the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    /// The parser refused the source.
    Unsupported(ariolos_score::Unsupported),
    /// The parsed model could not be exported.
    Export(ExportError),
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceError::Unsupported(u) => std::fmt::Display::fmt(u, f),
            SourceError::Export(e) => std::fmt::Display::fmt(e, f),
        }
    }
}

impl std::error::Error for SourceError {}

/// Lexes and parses LilyPond source (`ariolos_score::parse_export`, at most
/// `ariolos_score::parser::MAX_SOURCE_BYTES`) and exports the model with its head-token
/// offsets as source anchors. Beyond the editor's model it reads what `parse_export` reads
/// (other note names, `\relative`, the music of text-only bars, ..). For a source the editor's
/// parser reads completely it returns the same `{"musicxml", "srcmap"}` text as
/// [`export_request`] for that parser's model, source and positions.
pub fn export_source(text: &str) -> Result<String, SourceError> {
    let parsed = ariolos_score::parse_export(text).map_err(SourceError::Unsupported)?;
    let anchors: HashMap<String, usize> = parsed.parsed.positions.into_iter().collect();
    let source = Source {
        text,
        anchors: &anchors,
    };
    export_with(
        &parsed.parsed.score,
        Some(&source),
        parsed.names,
        &parsed.text_bars,
    )
    .and_then(|out| response(&out))
    .map_err(SourceError::Export)
}

/// The interpreted score as the exporter reads it before writing MusicXML: the timeline after
/// the same preparation (dissolved spacer voices, resolved ties and marks) and the measure
/// grid the MusicXML measures come from. Other renderings of the score (MIDI) use it so their
/// measures and ticks agree with the MusicXML. Its directions are as the playback reads them:
/// where a sloppy source makes LilyPond engrave a hairpin, text span or pedal differently
/// (a `\!` on the note its hairpin starts on), the MusicXML follows the engraving.
pub struct Interpreted {
    pub timeline: timeline::Timeline,
    pub measures: Vec<measures::Measure>,
    /// The parsed model, for blocks the timeline does not carry (`\midi`).
    pub score: Score,
}

/// The General MIDI program (1-128) of a LilyPond `midiInstrument` name. As in LilyPond, case
/// does not matter (`"Violin"` plays a violin); [`gm_name`] is the name as spelled in its table.
pub fn gm_program(name: &str) -> Option<u32> {
    layout::midi_program(name)
}

/// The General MIDI instrument name LilyPond's table spells for `name` (`"Violin"` is
/// `"violin"`), when `name` is one in any case.
pub fn gm_name(name: &str) -> Option<String> {
    gm_program(name).map(|_| name.to_ascii_lowercase())
}

/// The drum a `midiInstrument` name that is no General MIDI name stands for, as the drum
/// note LilyPond's `\drummode` reads (`"bass drum"`, `"Bass-Drums"` and `"snare drum"` are
/// `bassdrum` and `snare`): the name lowercased without spaces and hyphens, then without a
/// trailing `s` or `drum`, must be exactly one of LilyPond's long drum names.
pub fn instrument_drum(name: &str) -> Option<&'static str> {
    if gm_program(name).is_some() {
        return None;
    }
    let plain: String = name
        .chars()
        .filter(|c| !matches!(c, ' ' | '-'))
        .collect::<String>()
        .to_ascii_lowercase();
    let mut found: Option<&'static str> = None;
    for c in [
        Some(plain.as_str()),
        plain.strip_suffix('s'),
        plain.strip_suffix("drum"),
    ]
    .into_iter()
    .flatten()
    {
        let Some(d) = drums::drum(c) else {
            continue;
        };
        // A long name only: `bd` or `cl` are short names, not instrument names.
        if d.name != c || d.midi.is_none() {
            continue;
        }
        match found {
            Some(f) if f != d.name => return None,
            _ => found = Some(d.name),
        }
    }
    found
}

/// Lexes, parses (`parse_export`) and interprets LilyPond source without writing MusicXML.
/// Refuses what [`export_source`] refuses for the same reasons.
pub fn interpret_source(text: &str) -> Result<Interpreted, SourceError> {
    interpret(text, false)
}

/// [`interpret_source`] as played: `\unfolded` music inside printed repeats stands where it
/// is written and is listed in `Timeline::unprinted`, so times and measures after it differ
/// from the printed ones.
pub fn interpret_source_playback(text: &str) -> Result<Interpreted, SourceError> {
    interpret(text, true)
}

/// The interpretation the playback MIDI reads: as [`interpret_source`] (`playback`: as
/// [`interpret_source_playback`]), but of the score LilyPond's MIDI plays, the first one with
/// a `\midi` block (else the engraved one).
pub fn interpret_source_midi(text: &str, playback: bool) -> Result<Interpreted, SourceError> {
    interpret_with(text, playback, true)
}

/// [`interpret_source`] with the slurs as LilyPond engraves them, as the MusicXML writes them:
/// a `(` or `)` LilyPond ignores is left out and the rest renumbered (`Event::slur_fixes`),
/// so `slur_open` and `slur_close` no longer match the marks. The voices and events are the
/// same as in [`interpret_source`], one for one.
pub fn interpret_source_engraved_slurs(text: &str) -> Result<Interpreted, SourceError> {
    interpret_full(text, false, false, true)
}

fn interpret(text: &str, playback: bool) -> Result<Interpreted, SourceError> {
    interpret_with(text, playback, false)
}

fn interpret_with(text: &str, playback: bool, midi: bool) -> Result<Interpreted, SourceError> {
    interpret_full(text, playback, midi, false)
}

fn interpret_full(
    text: &str,
    playback: bool,
    midi: bool,
    engraved_slurs: bool,
) -> Result<Interpreted, SourceError> {
    let parsed = ariolos_score::parse_export(text).map_err(SourceError::Unsupported)?;
    lyrics::refuse_glued_settings(&ariolos_lex::tokenize(text)).map_err(SourceError::Export)?;
    let addresses = HashMap::new();
    let modes = chordmode::read(&parsed.parsed.score, &parsed.text_bars, parsed.names, None)
        .map_err(SourceError::Export)?;
    let walker = interp::Walker::new(
        &parsed.parsed.score,
        &addresses,
        parsed.names,
        &parsed.text_bars,
    )
    .map_err(SourceError::Export)?
    .with_modes(&modes)
    .for_interpretation();
    let walker = if playback {
        walker.for_playback()
    } else {
        walker
    };
    let walker = if midi { walker.for_midi() } else { walker };
    let (mut tl, _vstate, _extra) = walker
        .run(&parsed.parsed.score)
        .map_err(SourceError::Export)?;
    if engraved_slurs {
        layout::engrave_slurs(&mut tl);
    }
    layout::prepare(&mut tl).map_err(SourceError::Export)?;
    let measures = measures::grid(&tl).map_err(SourceError::Export)?;
    Ok(Interpreted {
        timeline: tl,
        measures,
        score: parsed.parsed.score,
    })
}

fn addr<T>(x: &T) -> usize {
    std::ptr::from_ref(x) as usize
}

pub use layout::SlurDrop;

/// One reading of a slur or phrasing slur post-event of a score ([`slur_reads`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlurRead {
    /// The address of the `Note`, `Chord`, `Rest` or `Spacing` that carries the post-event
    /// (on a chord: on the chord or one of its notes), `std::ptr::from_ref(node) as usize`;
    /// valid while the score is not changed.
    pub node: usize,
    pub phrasing: bool,
    /// `Start` for `(` or `\(`.
    pub side: timeline::Side,
    /// Why LilyPond does not engrave it, `None` when it does.
    pub dropped: Option<SlurDrop>,
    /// The voice it is read in (an index of the interpretation's voices), and whether that
    /// voice has lyrics (its slurs hold melismas).
    pub voice: usize,
    pub lyrics: bool,
}

/// Every slur and phrasing slur post-event of `score` (bars and variables alike) as the
/// interpretation reads it ([`interpret_source`]), with what LilyPond makes of it: the
/// verdicts the MusicXML's slurs follow (`layout::slur_plan`). A node the walk reads more than
/// once has a reading per time. Post-events the walk takes from elsewhere (after a tuplet's
/// braces, before a note in its text) are read on the event they go to, the node that does
/// not carry them.
pub fn slur_reads(score: &Score, names: NoteNames) -> Result<Vec<SlurRead>, ExportError> {
    let mut owners: Vec<usize> = Vec::new();
    let mut anchors: HashMap<usize, usize> = HashMap::new();
    let mut anchor = |item: &Item| {
        let mut add = |node: usize, owner: usize| {
            anchors.insert(node, owners.len());
            owners.push(owner);
        };
        match item {
            Item::Note(n) => add(addr(n), addr(n)),
            Item::Rest(r) => add(addr(r), addr(r)),
            Item::Mrest(s) | Item::Skip(s) => add(addr(s), addr(s)),
            Item::Chord(c) => {
                for cn in &c.notes {
                    add(addr(cn), addr(c));
                }
            }
            _ => {}
        }
    };
    for top in score.head.iter().chain(&score.tail) {
        match top {
            Top::Assign(a) => each_item(&a.value, &mut anchor),
            Top::Expr(e) => each_item(&e.value, &mut anchor),
            Top::Score(s) => {
                for e in &s.items {
                    if let ScoreEntry::Item(it) = e {
                        each_item(it, &mut anchor);
                    }
                }
            }
            _ => {}
        }
    }
    for m in &score.measures {
        for bar in m.bars.values() {
            if let Bar::Structured(b) = bar {
                for it in &b.items {
                    each_item(it, &mut anchor);
                }
            }
        }
    }
    let modes = chordmode::read(score, &[], names, None)?;
    let walker = interp::Walker::new(score, &anchors, names, &[])?
        .with_modes(&modes)
        .for_interpretation();
    let (tl, vstate, _extra) = walker.run(score)?;
    let mut out = Vec::new();
    for (v, voice) in tl.voices.iter().enumerate() {
        let Some(vs) = vstate.get(v) else { continue };
        let lyrics = voice.events.iter().any(|e| !e.lyrics.is_empty());
        let plan = layout::slur_plan(voice);
        for read in &vs.posts.slur_reads {
            let Some(src) = read.src else { continue };
            let Some(&node) = owners.get(src) else {
                continue;
            };
            // The event the post-event is on, and its mark.
            let Some(e) = voice.events.iter().position(|e| e.src == Some(src)) else {
                continue;
            };
            let Some(i) = voice.events[e]
                .marks
                .iter()
                .position(|m| *m == timeline::Mark::Slur(read.side, read.n))
            else {
                continue;
            };
            out.push(SlurRead {
                node,
                phrasing: read.phrasing,
                side: read.side,
                dropped: plan[e][i].as_ref().err().copied(),
                voice: v,
                lyrics,
            });
        }
    }
    Ok(out)
}

/// Calls `f` on `item` and every item inside it.
fn each_item<'a>(item: &'a Item, f: &mut impl FnMut(&'a Item)) {
    f(item);
    match item {
        Item::Tuplet(t) => t.items.iter().for_each(|x| each_item(x, f)),
        Item::Grace(g) => g.items.iter().for_each(|x| each_item(x, f)),
        Item::Seq(g) | Item::Sim(g) => g.items.iter().for_each(|x| each_item(x, f)),
        Item::AfterGrace(a) => {
            each_item(&a.main, f);
            a.items.iter().for_each(|x| each_item(x, f));
        }
        Item::Context(c) => each_item(&c.music, f),
        Item::Repeat(r) => {
            each_item(&r.music, f);
            r.alternatives
                .iter()
                .flatten()
                .for_each(|x| each_item(x, f));
        }
        Item::Lyricsto(l) => each_item(&l.music, f),
        Item::Addlyrics(a) => each_item(&a.music, f),
        Item::Mode(m) => each_item(&m.music, f),
        _ => {}
    }
}

/// Maps each anchor's JSON pointer to the address of the model node it names.
fn resolve_anchors(
    score: &Score,
    text_bars: &[TextBarMusic],
    source: &Source,
) -> Result<HashMap<usize, usize>, ExportError> {
    let len = source.text.chars().count();
    let mut out = HashMap::with_capacity(source.anchors.len());
    for (pointer, &offset) in source.anchors {
        if offset >= len {
            return Err(ExportError::request(
                "an anchor lies outside the source text",
            ));
        }
        let segs: Vec<&str> = pointer.split('/').skip(1).collect();
        if !pointer.starts_with('/') || segs.len() > MAX_POINTER_SEGMENTS {
            return Err(ExportError::request("an anchor is not a model pointer"));
        }
        let target = navigate(score, text_bars, &segs).ok_or_else(|| {
            ExportError::request("an anchor does not name a note, chord tone or rest")
        })?;
        out.insert(target, offset);
    }
    Ok(out)
}

fn index<'a, T>(list: &'a [T], seg: Option<&&str>) -> Option<&'a T> {
    let i: usize = seg?.parse().ok()?;
    list.get(i)
}

pub(crate) fn navigate(score: &Score, text_bars: &[TextBarMusic], segs: &[&str]) -> Option<usize> {
    match *segs.first()? {
        "text" => {
            let bar = index(text_bars, segs.get(1))?;
            if segs.get(2) != Some(&"items") {
                return None;
            }
            item_at(index(&bar.items, segs.get(3))?, &segs[4..])
        }
        "head" | "tail" => {
            let tops = if segs[0] == "head" {
                &score.head
            } else {
                &score.tail
            };
            let top = index(tops, segs.get(1))?;
            match top {
                Top::Assign(a) if segs.get(2) == Some(&"value") => item_at(&a.value, &segs[3..]),
                Top::Expr(e) if segs.get(2) == Some(&"value") => item_at(&e.value, &segs[3..]),
                Top::Score(s) if segs.get(2) == Some(&"items") => {
                    match index(&s.items, segs.get(3))? {
                        ScoreEntry::Item(it) => item_at(it, &segs[4..]),
                        ScoreEntry::Block(_) => None,
                    }
                }
                _ => None,
            }
        }
        "measures" => {
            let m = index(&score.measures, segs.get(1))?;
            if segs.get(2) != Some(&"bars") {
                return None;
            }
            let bar = m.bars.get(*segs.get(3)?)?;
            match bar {
                Bar::Structured(b) if segs.get(4) == Some(&"items") => {
                    item_at(index(&b.items, segs.get(5))?, &segs[6..])
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn item_at(item: &Item, segs: &[&str]) -> Option<usize> {
    if segs.is_empty() {
        return match item {
            Item::Note(n) => Some(addr(n)),
            Item::Rest(r) => Some(addr(r)),
            Item::Mrest(s) | Item::Skip(s) => Some(addr(s)),
            Item::Chord(c) => Some(addr(c)),
            _ => None,
        };
    }
    let first = segs[0];
    let rest = &segs[1..];
    match item {
        Item::Chord(c) if first == "notes" => {
            if rest.len() != 1 {
                return None;
            }
            index(&c.notes, rest.first()).map(addr)
        }
        Item::Tuplet(t) if first == "items" => item_at(index(&t.items, rest.first())?, &rest[1..]),
        Item::Grace(g) if first == "items" => item_at(index(&g.items, rest.first())?, &rest[1..]),
        Item::Seq(g) | Item::Sim(g) if first == "items" => {
            item_at(index(&g.items, rest.first())?, &rest[1..])
        }
        Item::AfterGrace(a) if first == "main" => item_at(&a.main, rest),
        Item::AfterGrace(a) if first == "items" => {
            item_at(index(&a.items, rest.first())?, &rest[1..])
        }
        Item::Context(c) if first == "music" => item_at(&c.music, rest),
        Item::Repeat(r) if first == "music" => item_at(&r.music, rest),
        Item::Repeat(r) if first == "alternatives" => {
            item_at(index(r.alternatives.as_deref()?, rest.first())?, &rest[1..])
        }
        Item::Lyricsto(l) if first == "music" => item_at(&l.music, rest),
        Item::Addlyrics(a) if first == "music" => item_at(&a.music, rest),
        Item::Mode(m) if first == "music" => item_at(&m.music, rest),
        _ => None,
    }
}
