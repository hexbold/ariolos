//! The score view of an engraving: per page the SVG, the click targets with LilyPond's
//! source positions ([`Anchor`]) and the measure boxes for the playback cursor
//! ([`MeasureBox`]), as one JSON reply ([`reply`], the protocol of `ariolos score engrave`,
//! sampled in `docs/architecture.md`).
//!
//! Anchors are the objects LilyPond's PDF links to its source (point-and-click): note heads,
//! rests, post-events (articulations, dynamics, hairpins, texts, slurs, pedal marks), ties,
//! tuplet and octave brackets, syllables with their hyphens and extenders. Each carries the
//! numbers of LilyPond's `textedit` link for the same object ([`crate::source`]). Objects
//! LilyPond does not link (stems, beams, flags, dots, accidentals, staff and bar lines, clefs)
//! have none, nor has an object whose source position is unknown. The pieces of one object in
//! one system (the glyphs of `mf`, the halves of a tie broken over a system end are in two
//! systems) make one anchor.
//!
//! Boxes are fractions of the page (0..1, origin top left), unpadded ink boxes.

use std::collections::HashMap;
use std::fmt::Write as _;

use ariolos_score::frac::Frac;
use serde::ser::{SerializeSeq, SerializeStruct};
use serde::{Serialize, Serializer};
use serde_json::{json, Value};

use crate::combine::{self, Applied, Spec};
use crate::dump::{item_bounds, role_name};
use crate::font::{Font, MusicFont};
use crate::layout::fit::{Advice, Fit, FitOutcome};
use crate::layout::paper::Paper;
use crate::layout::visibility::HideEmpty;
use crate::layout::{self, Options, View};
use crate::scene::{Engraving, EventPart, Item, MeasurePart, Rect, Role, Shape, SyllablePart, Target};
use crate::source::{Lines, SourceMap};
use crate::svg::app_page_svg;
use crate::{front, notation, text, Error};

/// Version of the reply's shape ([`reply`]).
pub const FORMAT: u32 = 1;

/// Staff spaces of padding above the top staff line and below the bottom one of a measure box.
const MEASURE_PAD: f32 = 1.0;

/// Smallest and largest staff space a request may ask for, in millimetres.
pub const STAFF_SPACE_MM: std::ops::RangeInclusive<f32> = 1.0..=3.0;

/// What to engrave for the score view.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub font: MusicFont,
    /// One endless strip instead of pages.
    pub endless: bool,
    /// Millimetres per staff space (default 1.75, [`STAFF_SPACE_MM`]).
    pub staff_space_mm: Option<f32>,
    /// The project's display setting. When set, it alone gives the view and the staff size
    /// (`endless` and `staff_space_mm` above must stay unset), bars wider than their line are
    /// warned (`layout.overfull_width`) and the reply echoes what was applied (`"display"`,
    /// [`reply`]). A bad setting is refused as `request.display`, `at` naming its key.
    pub display: Option<Display>,
}

impl Default for Request {
    fn default() -> Request {
        Request { font: crate::DEFAULT_FONT, endless: false, staff_space_mm: None, display: None }
    }
}

/// A project's display setting as the engraver takes it (`ScoreDisplay` in `ariolos-core`
/// holds the stored form; the CLI maps one to the other).
#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    /// The paper of the paged view (and of the PDF).
    pub paper: Paper,
    /// The paper lies on its long side ([`Paper::oriented`]).
    pub landscape: bool,
    /// Millimetres per staff space ([`STAFF_SPACE_MM`]); with `fit`, the largest size.
    pub staff_space_mm: f32,
    /// Shrink the staff size until the score fits the paper, down to
    /// [`layout::fit::FIT_MIN_MM`]; ignored by the endless strip.
    pub fit: bool,
    /// One endless strip; paper and fit are ignored. [`pdf`] ignores it.
    pub endless: bool,
    /// Hide the staves that rest through a system ([`layout::visibility`]); the strip is one
    /// system, the first.
    pub hide_empty: HideEmpty,
    /// Combine player pairs on one staff ([`combine`]); `None` is off. Applied once, to the
    /// pages, the fit, the strip and the PDF alike.
    pub combine: Option<Spec>,
}

impl Default for Display {
    fn default() -> Display {
        Display { paper: Paper::A4, landscape: false, staff_space_mm: 1.75, fit: false, endless: false, hide_empty: HideEmpty::Off, combine: None }
    }
}

impl Display {
    /// The layout options of the setting: the strip or pages of its paper, its staff size (with
    /// `fit` the largest; fit for pages only), its hiding, and bars wider than their line warned
    /// (`layout.overfull_width`). The staff size is taken as it is: [`STAFF_SPACE_MM`] is the
    /// caller's check. `combine` is no layout option; it applies to the piece ([`combine::apply`]).
    pub fn options(&self) -> Options {
        let view = if self.endless { View::Endless } else { View::Pages(self.paper.oriented(self.landscape)) };
        Options {
            view,
            staff_space_mm: self.staff_space_mm,
            fit: (self.fit && !self.endless).then(Fit::default),
            warn_overfull_width: true,
            hide_empty: self.hide_empty,
            ..Options::default()
        }
    }
}

/// Why there is no reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The parser refuses the source: its category code (`ariolos_score::Category::code`), as
    /// `ariolos score parse` reports it.
    Parse(&'static str),
    /// The engraver refuses it (`front.*`) or the request ([`Request`] out of range,
    /// `request.*`).
    Engrave(Error),
}

/// A click target ([`Engraved::anchors`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    /// The object's address (README, "Addresses").
    pub addr: String,
    pub role: Role,
    /// LilyPond's `textedit` numbers: line from 1, column and end column ([`Lines::position`]).
    pub line: u32,
    pub col: u32,
    pub end_col: u32,
    /// Fractions of the page.
    pub rect: Rect,
}

/// One engraved measure in one system ([`Engraved::measures`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MeasureBox {
    /// Measure index in reading order from 0 (the engraved measure, [`crate::ir::Piece::measures`]).
    pub k: usize,
    /// Its bar number: `k + 1`, or `k` when measure 0 is a pickup.
    pub n: usize,
    /// Fractions of the page: from the measure's start to its closing bar line, from its top
    /// staff line to its bottom one, padded by [`MEASURE_PAD`].
    pub rect: Rect,
}

/// An engraving with what the score view needs beside it.
pub struct Engraved {
    pub engraving: Engraving,
    /// Front-end warnings, then the layout's ([`Engraving::warnings`]).
    pub warnings: Vec<Error>,
    pub sources: SourceMap,
    /// Measure 0 is shorter than its meter (`\partial`).
    pub pickup: bool,
    pub font: MusicFont,
}

/// Engraves `source` for the score view.
pub fn engrave(source: &str, req: &Request) -> Result<Engraved, Refusal> {
    engrave_report(source, req, false).map(|(e, _)| e)
}

/// The layout options of a request, or its refusal (`request.*`).
fn options(req: &Request) -> Result<Options, Refusal> {
    let range = || format!("the staff space is {} to {} mm", STAFF_SPACE_MM.start(), STAFF_SPACE_MM.end());
    let Some(d) = &req.display else {
        let mut opts = if req.endless { Options::endless() } else { Options::default() };
        if let Some(mm) = req.staff_space_mm {
            if !STAFF_SPACE_MM.contains(&mm) {
                return Err(Refusal::Engrave(Error::new("request.staff_space", range())));
            }
            opts.staff_space_mm = mm;
        }
        return Ok(opts);
    };
    let refuse = |e: Error| Err(Refusal::Engrave(e));
    if req.endless || req.staff_space_mm.is_some() {
        let message = "the display setting gives the view and the staff size; leave the request's own unset";
        return refuse(Error::new("request.display", message));
    }
    if !STAFF_SPACE_MM.contains(&d.staff_space_mm) {
        return refuse(Error::new("request.display", range()).at("staff_space_mm"));
    }
    Ok(d.options())
}

/// What the display setting applied beside the engraving: the fit's outcome, and the combined
/// pairs when it combines (`None` when it does not).
struct Applying {
    fit: Option<FitOutcome>,
    combined: Option<Vec<Applied>>,
}

/// [`engrave`], and what the display setting applied. With `advise`, a paged engraving that does
/// not fit gets one more warning after the layout's, the larger-paper advice ([`advice_warning`]);
/// the paper is the setting's, else A4 (what a request without a setting engraves).
fn engrave_report(source: &str, req: &Request, advise: bool) -> Result<(Engraved, Applying), Refusal> {
    let opts = options(req)?;
    let parsed = ariolos_score::parse_detailed(source).map_err(|e| Refusal::Parse(e.category().code()))?;
    let (piece, mut warnings, sources) = front::from_parsed_with_sources(source, &parsed).map_err(Refusal::Engrave)?;
    drop(parsed); // The IR and source offsets own all data needed during fit and layout.
    let pickup = piece.measures.first().is_some_and(|m| {
        let full = Frac::new(i128::from(m.time.num()), i128::from(m.time.den));
        full.is_some_and(|f| m.length < f)
    });
    // Spans nothing ends, read from the source itself (not from combined staves).
    warnings.extend(layout::unterminated(&piece));
    // Combining runs once, before the notation and outside the fit's search; its refusals
    // (`combine.*`) follow the front end's warnings.
    let (piece, combined) = match req.display.as_ref().and_then(|d| d.combine.as_ref()) {
        Some(spec) => {
            let c = combine::apply(&piece, spec);
            warnings.extend(c.warnings);
            (c.piece, Some(c.pairs))
        }
        None => (piece, None),
    };
    let notated = notation::notate(&piece);
    let paper = advise.then(|| req.display.as_ref().map_or(Paper::A4, |d| d.paper));
    let outcome = layout::layout_outcome(&piece, &notated, req.font.font(), &opts, paper);
    let (engraving, fit) = (outcome.engraving, outcome.fit);
    warnings.extend(engraving.warnings.iter().cloned());
    warnings.extend(outcome.advice.zip(paper).map(|(a, p)| advice_warning(a, p)));
    Ok((Engraved { engraving, warnings, sources, pickup, font: req.font }, Applying { fit, combined }))
}

/// The warning for the advice on an engraving on `paper` ([`layout::Outcome::advice`]):
/// `layout.fit_holds` (`at` none) or `layout.larger_paper` (`at` the paper name that holds the
/// score, none when no paper does). The client words the notice itself; the message is for logs
/// and for the command line (`examples/engrave.rs`).
pub fn advice_warning(advice: Advice, paper: Paper) -> Error {
    match advice {
        Advice::FitHolds => Error::new(
            "layout.fit_holds",
            format!("the score does not fit {} at the set staff size, but fitting the staff size to the page holds it", paper.label()),
        ),
        Advice::Larger(Some(p)) => Error::new(
            "layout.larger_paper",
            format!("the score does not fit {} at a readable staff size; {} holds it", paper.label(), p.label()),
        )
        .at(p.name()),
        Advice::Larger(None) => Error::new(
            "layout.larger_paper",
            format!("the score does not fit {} at a readable staff size, and no larger paper holds it", paper.label()),
        ),
    }
}

/// The PDF of `source` for download: always pages (the endless strip of a display
/// setting is ignored), on the setting's paper and staff size, fitted when it asks for that.
pub fn pdf(source: &str, req: &Request) -> Result<Vec<u8>, Refusal> {
    let mut req = req.clone();
    req.endless = false;
    if let Some(d) = req.display.as_mut() {
        d.endless = false;
    }
    let e = engrave(source, &req)?;
    Ok(crate::pdf::to_pdf(&e.engraving, e.music_font()))
}

impl Engraved {
    fn music_font(&self) -> &'static Font {
        self.font.font()
    }

    /// The SVG of page `page` in the compact form ([`app_page_svg`]): addresses and roles on every
    /// item (`data-a`, `data-role`), text as outlines, so the page needs no font.
    pub fn page_svg(&self, page: usize) -> String {
        app_page_svg(&self.engraving, page, self.music_font())
    }

    /// Page size in millimetres.
    pub fn page_mm(&self, page: usize) -> (f32, f32) {
        let mm = self.engraving.staff_space_mm;
        self.engraving.pages.get(page).map_or((0.0, 0.0), |p| (p.width * mm, p.height * mm))
    }

    /// The click targets of page `page` in reading order (systems top down, items in drawing
    /// order); `lines` is [`Lines`] of the engraved source.
    pub fn anchors(&self, page: usize, lines: &Lines) -> Vec<Anchor> {
        let Some(pg) = self.engraving.pages.get(page) else { return Vec::new() };
        let font = self.music_font();
        let (w, h) = (pg.width.max(f32::EPSILON), pg.height.max(f32::EPSILON));
        let mut out: Vec<Anchor> = Vec::new();
        // (system, target) -> index into `out`: the pieces of one object in one system.
        let mut seen: HashMap<(usize, Target), usize> = HashMap::new();
        let mut add = |sys: usize, it: &Item, dx: f32, dy: f32| {
            let Some(offset) = self.offset(it) else { return };
            let Some((line, col, end_col)) = lines.position(offset) else { return };
            let b = item_bounds(&it.shape, font).translate(dx, dy);
            let rect = Rect::new(b.x0 / w, b.y0 / h, b.x1 / w, b.y1 / h);
            match seen.get(&(sys, it.addr.target)) {
                Some(&i) => out[i].rect = out[i].rect.union(&rect),
                None => {
                    seen.insert((sys, it.addr.target), out.len());
                    out.push(Anchor { addr: self.engraving.address(&it.addr), role: it.role, line, col, end_col, rect });
                }
            }
        };
        for it in &pg.items {
            add(usize::MAX, it, 0.0, 0.0);
        }
        for (s, sys) in pg.systems.iter().enumerate() {
            for it in &sys.items {
                add(s, it, sys.origin.0, sys.origin.1);
            }
        }
        out
    }

    /// The source offset an item links to, if LilyPond links that kind of object (module
    /// comment) and its position is known.
    fn offset(&self, it: &Item) -> Option<usize> {
        if it.addr.derived {
            return None;
        }
        match it.addr.target {
            Target::Event { element, part } => {
                let id = &self.engraving.elements.get(element as usize)?.id;
                let ev = self.sources.events.get(id)?;
                match (part, it.role) {
                    (EventPart::Head(k), Role::NoteHead) => *ev.heads.get(usize::from(k))?,
                    (EventPart::Whole, Role::Rest) => ev.head,
                    (EventPart::Mark(k), _) => *ev.marks.get(usize::from(k))?,
                    (EventPart::Tie(k), Role::Tie) => *ev.ties.get(usize::from(k))?,
                    (EventPart::Tuplet(k), Role::Tuplet) => *ev.tuplets.get(usize::from(k))?,
                    _ => None,
                }
            }
            Target::Measure { label, part } if it.role == Role::Ottava => {
                let (staff, change) = match part {
                    MeasurePart::Ottava(staff) => (staff, None),
                    MeasurePart::OttavaChange { staff, change } => (staff, Some(change as usize)),
                    _ => return None,
                };
                self.sources.ottavas.get(&(label, staff as usize, change)).copied()
            }
            Target::Syllable { line, syllable, part } => {
                let s = self.sources.lyrics.get(usize::from(line))?.get(syllable as usize)?;
                match part {
                    SyllablePart::Text => s.text,
                    SyllablePart::Stanza => s.stanza,
                    SyllablePart::Hyphen => s.hyphen,
                    SyllablePart::Extender => s.extender,
                }
            }
            _ => None,
        }
    }

    /// The measure boxes of page `page`, in reading order.
    pub fn measures(&self, page: usize) -> Vec<MeasureBox> {
        let Some(pg) = self.engraving.pages.get(page) else { return Vec::new() };
        let (w, h) = (pg.width.max(f32::EPSILON), pg.height.max(f32::EPSILON));
        let mut out = Vec::new();
        for sys in &pg.systems {
            // From the top staff line to the bottom one (staves of one line included).
            let (top, bottom) = sys
                .items
                .iter()
                .filter(|i| i.role == Role::StaffLine)
                .filter_map(|i| match i.shape {
                    Shape::Line { y0, y1, .. } => Some((y0.min(y1), y0.max(y1))),
                    _ => None,
                })
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), (y0, y1)| (a.min(y0), b.max(y1)));
            let (top, bottom) = if top <= bottom {
                (top, bottom)
            } else {
                (0.0, sys.staff_tops.last().copied().unwrap_or(0.0) + 4.0)
            };
            let (y0, y1) = (sys.origin.1 + top - MEASURE_PAD, sys.origin.1 + bottom + MEASURE_PAD);
            for (i, &(x0, x1)) in sys.measure_x.iter().enumerate() {
                let k = sys.first_measure + i;
                let (x0, x1) = (sys.origin.0 + x0, sys.origin.0 + x1);
                out.push(MeasureBox {
                    k,
                    n: if self.pickup { k } else { k + 1 },
                    rect: Rect::new(x0 / w, (y0 / h).max(0.0), x1 / w, (y1 / h).min(1.0)),
                });
            }
        }
        out
    }

    /// Warnings for characters the text font lacks (they print as gaps), one per text item;
    /// the message names the code points, not the text.
    fn missing_characters(&self) -> Vec<Error> {
        let pages = &self.engraving.pages;
        let items = pages.iter().flat_map(|p| p.items.iter().chain(p.systems.iter().flat_map(|s| s.items.iter())));
        items
            .filter_map(|it| match &it.shape {
                Shape::Text { text: t, style, .. } => {
                    let m = text::missing(t, *style);
                    (!m.is_empty()).then(|| {
                        let mut codes = String::new();
                        for (i, c) in m.iter().enumerate() {
                            let _ = write!(codes, "{}U+{:04X}", if i > 0 { ", " } else { "" }, *c as u32);
                        }
                        Error::new("text.missing", format!("the text font has no glyph for {codes}; it is left blank"))
                    })
                }
                _ => None,
            })
            .collect()
    }
}

/// The engraver's identity for caches: crate version and [`crate::LAYOUT_REVISION`].
pub fn engraver_version() -> String {
    format!("{}+layout.{}", env!("CARGO_PKG_VERSION"), crate::LAYOUT_REVISION)
}

/// Six decimals are a hundredth of a point on an A4 page; enough for click targets.
fn frac(v: f32) -> f64 {
    (f64::from(v) * 1e6).round() / 1e6
}

/// Two decimals of a millimetre.
fn mm(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

fn error_json(e: &Error) -> Value {
    json!({"code": e.code, "message": e.message, "at": e.at})
}

/// The reply of `ariolos score engrave` for `source` (a sample in `docs/architecture.md`):
///
/// ```text
/// {"format": 1, "engraver": "<version>", "font": "emmentaler"|"bravura",
///  "pages": [{"svg", "width_mm", "height_mm",
///             "anchors": [{"a", "role", "line", "col", "end_col", "left", "top", "width", "height"}],
///             "measures": [{"k", "n", "left", "top", "width", "height"}]}],
///  "warnings": [{"code", "message", "at"}]}
/// ```
///
/// With [`Request::display`] the reply has one key more, what was applied:
///
/// ```text
///  "display": {"paper": "a4"|"a3"|"a2"|"b4"|"letter"|"legal"|"tabloid", "landscape"?: true,
///              "endless", "staff_space_mm" (engraved, 0.01 mm), "fit": null | {"fits", "engravings"}, "hide_empty"?: "after_first"|"all",
///              "combined"?: [{"streams": [a, b], "name", "short"}]}
/// ```
///
/// `landscape` is there only when set. `hide_empty` is there only when the setting is not `off` (whether or not a staff is hidden)
/// and `combined` only when the setting combines (the pairs applied, from the top staff down, each
/// with the names drawn or `null`), so the echo of a setting without them keeps its bytes.
pub fn reply(source: &str, req: &Request) -> Result<String, Refusal> {
    serde_json::to_string(&response(source, req)?).map_err(invalid_reply)
}

/// The byte length of the default [`reply`] (`score engrave --check`), through the same
/// serialization, escaped strings and punctuation included, without keeping any SVG or JSON.
pub fn checked_reply_len(source: &str) -> Result<usize, Refusal> {
    #[derive(Default)]
    struct Counter(usize);
    impl std::io::Write for Counter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    let mut counter = Counter::default();
    serde_json::to_writer(&mut counter, &response(source, &Request::default())?).map_err(invalid_reply)?;
    Ok(counter.0)
}

fn invalid_reply(_: serde_json::Error) -> Refusal {
    Refusal::Engrave(Error::new("engrave.failed", "Invalid page geometry."))
}

// Keep the wire's alphabetical key order. The CLI inserts its revision before the pages.
#[derive(Serialize)]
struct Reply {
    #[serde(skip_serializing_if = "Option::is_none")]
    display: Option<Value>,
    engraver: String,
    font: &'static str,
    format: u32,
    pages: Pages,
    warnings: Vec<Value>,
}

struct Pages {
    score: Engraved,
    lines: Lines,
}

#[derive(Serialize)]
struct Page {
    anchors: Vec<Anchor>,
    height_mm: f64,
    measures: Vec<MeasureBox>,
    svg: String,
    width_mm: f64,
}

// Write the fields directly from the geometry. Building a JSON object per
// click target would allocate strings and a map for every note on the page.
impl Serialize for Anchor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let r = self.rect;
        let mut a = serializer.serialize_struct("Anchor", 9)?;
        a.serialize_field("a", &self.addr)?;
        a.serialize_field("col", &self.col)?;
        a.serialize_field("end_col", &self.end_col)?;
        a.serialize_field("height", &frac(r.y1 - r.y0))?;
        a.serialize_field("left", &frac(r.x0))?;
        a.serialize_field("line", &self.line)?;
        a.serialize_field("role", role_name(self.role))?;
        a.serialize_field("top", &frac(r.y0))?;
        a.serialize_field("width", &frac(r.x1 - r.x0))?;
        a.end()
    }
}

impl Serialize for MeasureBox {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let r = self.rect;
        let mut m = serializer.serialize_struct("MeasureBox", 6)?;
        m.serialize_field("height", &frac(r.y1 - r.y0))?;
        m.serialize_field("k", &self.k)?;
        m.serialize_field("left", &frac(r.x0))?;
        m.serialize_field("n", &self.n)?;
        m.serialize_field("top", &frac(r.y0))?;
        m.serialize_field("width", &frac(r.x1 - r.x0))?;
        m.end()
    }
}

impl Serialize for Pages {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error as _;
        let e = &self.score;
        let count = e.engraving.pages.len();
        if count == 0 {
            return Err(S::Error::custom("empty engraving"));
        }
        let mut pages = serializer.serialize_seq(Some(count))?;
        let numbers: Vec<usize> = (0..count).collect();
        let written = crate::cores::map(&numbers, |&p| (e.anchors(p, &self.lines), e.measures(p), e.page_svg(p)));
        for (p, (anchors, measures, svg)) in written.into_iter().enumerate() {
            let (w, h) = e.page_mm(p);
            // serde_json would silently replace non-finite numbers with null.
            let valid = |r: Rect| [r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0].iter().all(|v| v.is_finite());
            if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0
                || !anchors.iter().all(|a| valid(a.rect)) || !measures.iter().all(|m| valid(m.rect))
            {
                return Err(S::Error::custom("invalid geometry"));
            }
            if !svg.starts_with("<svg") {
                return Err(S::Error::custom("invalid page"));
            }
            pages.serialize_element(&Page {
                anchors,
                height_mm: mm(h),
                measures,
                svg,
                width_mm: mm(w),
            })?;
        }
        pages.end()
    }
}

fn response(source: &str, req: &Request) -> Result<Reply, Refusal> {
    let (e, applied) = engrave_report(source, req, true)?;
    let mut warnings: Vec<Value> = e.warnings.iter().map(error_json).collect();
    warnings.extend(e.missing_characters().iter().map(error_json));
    let display = if let Some(d) = &req.display {
        let mut display = json!({
            "paper": d.paper.name(),
            "endless": d.endless,
            "staff_space_mm": mm(e.engraving.staff_space_mm),
            "fit": applied.fit.map(|f| json!({"fits": f.fits, "engravings": f.engravings})),
        });
        if d.landscape {
            display["landscape"] = json!(true);
        }
        if d.hide_empty != HideEmpty::Off {
            display["hide_empty"] = json!(d.hide_empty.name());
        }
        if let Some(pairs) = &applied.combined {
            let pairs: Vec<Value> =
                pairs.iter().map(|p| json!({"streams": p.streams, "name": p.name, "short": p.short})).collect();
            display["combined"] = json!(pairs);
        }
        Some(display)
    } else {
        None
    };
    Ok(Reply {
        display,
        engraver: engraver_version(),
        font: req.font.name(),
        format: FORMAT,
        pages: Pages { score: e, lines: Lines::new(source) },
        warnings,
    })
}
