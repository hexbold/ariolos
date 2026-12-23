//! Layout: from the IR and its notation to an engraved [`scene::Engraving`].
//!
//! Stages, each behind a small function API in its own file so they can be improved apart:
//!
//! | file | job | input | cacheable per |
//! |---|---|---|---|
//! | [`columns`] | rhythmic columns of a measure; heads, accidentals, dots, ledgers, rests, unbeamed stems | one measure + its notation + font | measure |
//! | [`spacing`] | springs and rods of a measure; prefatory items (clef, key, time) | columns of one measure | measure |
//! | [`labels`] | system start: system bar, braces, brackets, instrument and group names in columns | the score's staves and groups | piece |
//! | [`breaking`] | line breaks by dynamic programming, force per line | per-measure space-force functions | global, cheap |
//! | [`system`] | draws one system: staves, prefatory items, notes, beams, ties, bar lines; staff distances | the line's measures | system |
//! | [`pages`] | page breaks, title block, system positions | system heights | global, cheap |
//! | [`paper`], [`fit`] | paper sizes; the largest staff size that fits the paper; the larger-paper advice | engravings at several sizes | global |
//! | [`stems`], [`beams`], [`ties`] | stem lengths, beam geometry, tie shapes | one note / group / tie | item |
//! | [`glissandi`], [`trills`], [`ottavas`] | pairing, spacing and drawing across systems | endpoints and placed notes | piece, then system |
//! | [`voltas`] | volta brackets of repeat endings over the top staff | one system | system |
//! | [`visibility`] | which staves a system shows (resting staves hidden, merged staves) | the piece | piece |
//!
//! Units are staff spaces (sp), y down. Inside a system every staff's items are first built
//! in staff coordinates (y = 0 on the top line, 4 on the bottom line), then moved to the
//! staff's place. Staff positions (steps) are half spaces with 0 on the middle line, positive
//! up: `y = 2 - pos / 2`.

pub mod beams;
pub mod breaking;
pub mod columns;
pub mod fit;
pub mod glissandi;
pub mod labels;
pub mod lyrics;
pub mod marks;
pub mod outside;
pub mod ottavas;
pub mod pages;
pub mod paper;
pub mod slurs;
pub mod spacing;
pub mod stems;
pub mod system;
pub mod ties;
pub mod trills;
pub mod tuplets;
pub mod view;
pub mod visibility;
pub mod voltas;

use ariolos_score::frac::Frac;

use crate::font::Font;
use crate::ir::{self, Piece};
use crate::notation::Notated;
use crate::scene::{Element, Engraving};

/// How the score is laid out.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// Pages of the given size; lines and pages are broken.
    Pages(PageSetup),
    /// One system at natural widths on one strip as wide as needed (a scrolling view).
    Endless,
}

/// Page size and margins in millimetres.
///
/// The default is A4 portrait: top and bottom margin 10 mm, left and right 15 mm, first
/// system indented by 15 mm. Narrow margins leave the most room for music, and Gould's margins
/// ("Behind Bars", page layout) are of the same order. The values are LilyPond's documented
/// `\paper` defaults, so a score keeps its line width when it is engraved by either.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSetup {
    pub width_mm: f32,
    pub height_mm: f32,
    pub margin_top_mm: f32,
    pub margin_bottom_mm: f32,
    pub margin_left_mm: f32,
    pub margin_right_mm: f32,
    /// Indent of the first system when it has no names (with names, the names take the room
    /// they need: [`indents`]).
    pub indent_mm: f32,
}

impl Default for PageSetup {
    fn default() -> Self {
        PageSetup {
            width_mm: 210.0,
            height_mm: 297.0,
            margin_top_mm: 10.0,
            margin_bottom_mm: 10.0,
            margin_left_mm: 15.0,
            margin_right_mm: 15.0,
            indent_mm: 15.0,
        }
    }
}

/// Layout options.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub view: View,
    /// Millimetres per staff space. 1.75 mm gives a 7 mm staff, a common size for piano music
    /// (Gould, "Staff size": rastral 3). With
    /// [`Options::fit`] the largest size the fit takes.
    pub staff_space_mm: f32,
    /// Factor on the duration table of [`spacing::duration_space`] (1.0 = the calibrated
    /// table, quarter 3.3 sp).
    pub spacing: f32,
    /// Line starts (first measure index of every system after the first) of the previous
    /// engraving. While editing, breaking keeps them unless moving one gains more than
    /// [`breaking::STICKY_PENALTY`], so the page does not jump.
    pub previous_breaks: Option<Vec<usize>>,
    /// Shrink the staff size until the score fits its pages ([`fit`]; paged view only, and
    /// [`Options::previous_breaks`] is ignored then). Off by default.
    pub fit: Option<fit::Fit>,
    /// Warn `layout.overfull_width` for a system wider than its line (a bar that does not fit
    /// even at its least widths; drawn beyond the right margin). Off by default.
    pub warn_overfull_width: bool,
    /// Hide the staves that rest through a system ([`visibility`]). Off by default.
    pub hide_empty: visibility::HideEmpty,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            view: View::Pages(PageSetup::default()),
            staff_space_mm: 1.75,
            spacing: 1.0,
            previous_breaks: None,
            fit: None,
            warn_overfull_width: false,
            hide_empty: visibility::HideEmpty::Off,
        }
    }
}

impl Options {
    /// The endless view with default sizes.
    pub fn endless() -> Options {
        Options { view: View::Endless, ..Options::default() }
    }
}

/// Page geometry in staff spaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageMetrics {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub indent: f32,
}

impl PageMetrics {
    pub fn from_setup(p: &PageSetup, mm: f32) -> PageMetrics {
        let mm = if mm > 0.0 { mm } else { 1.75 };
        PageMetrics {
            width: p.width_mm / mm,
            height: p.height_mm / mm,
            top: p.margin_top_mm / mm,
            bottom: p.margin_bottom_mm / mm,
            left: p.margin_left_mm / mm,
            right: p.margin_right_mm / mm,
            indent: p.indent_mm / mm,
        }
    }

    /// Width of a full system (between the margins).
    pub fn line_width(&self) -> f32 {
        (self.width - self.left - self.right).max(10.0)
    }
}

/// Element index of every drawn event: `[measure][measure voice][event]`; `None` for spacers.
pub type ElementTable = Vec<Vec<Vec<Option<u32>>>>;

/// Element index of every event, spacers included (`[measure][measure voice][event]`): what
/// addresses refer to ([`crate::scene::Target::Event`]).
pub type EventTable = Vec<Vec<Vec<u32>>>;

/// Shortest line a system gets, whatever its names take.
pub const MIN_LINE_WIDTH: f32 = 10.0;

/// How far the staves of the first system and of the others start right of the left margin.
/// Names may hang into the left margin up to [`NAME_PAPER_EDGE`] from the paper edge, so the
/// lines keep their length; the staves move right only by what the names need beyond that.
/// The first system is indented by at least the page's indent (15 mm on A4).
pub fn indents(pm: &PageMetrics, labels: &[labels::Labels; 2]) -> [f32; 2] {
    let room = (pm.left - NAME_PAPER_EDGE).max(0.0);
    let first = if labels[0].width > 0.0 { (labels[0].width - room).max(pm.indent) } else { pm.indent };
    [first, (labels[1].width - room).max(0.0)]
}

/// Least white between a name hanging into the margin and the paper edge.
pub const NAME_PAPER_EDGE: f32 = 0.8;

/// Everything per measure that breaking and drawing share, and the system starts.
struct Prepared {
    glissandi: Vec<glissandi::Link>,
    cols: Vec<columns::MeasureColumns>,
    spc: Vec<spacing::MeasureSpacing>,
    /// The same for a measure that starts a line, where it differs: the columns
    /// ([`columns::line_start_notation`]), and the spacing with them or without the room a bar
    /// line before the measure asks for ([`marks::edge_rods`]).
    cols_start: Vec<Option<columns::MeasureColumns>>,
    spc_start: Vec<Option<spacing::MeasureSpacing>>,
    /// The spacing without the rules after a dot but the white before a sign
    /// ([`spacing::DotRules::Signs`]), as `spc` and `spc_start`, which a breaking that saves a
    /// page only without them gives way to ([`paged_systems`]); `None` when no measure holds a
    /// dot.
    plain: Option<(Vec<spacing::MeasureSpacing>, Vec<Option<spacing::MeasureSpacing>>)>,
    pref: Vec<spacing::Prefatory>,
    labels: [labels::Labels; 2],
    /// How far each measure's texts reach right ([`marks::line_end_reach`]), and the longest.
    reach: Vec<Vec<(breaking::ReachFrom, f32)>>,
    reach_max: f32,
    /// Octave brackets already bounded by their first and last pitched notes.
    ottavas: Vec<ottavas::PreparedSpan>,
}

impl Prepared {
    fn new(piece: &Piece, notated: &Notated, font: &Font, opts: &Options, n: usize, links: &[ties::TieLink], trills: &[trills::Trill]) -> Prepared {
        let glissandi = glissandi::collect(piece).0;
        let endpoints = trills::by_measure(trills);
        let trills_at = |k: usize| endpoints.get(&k).map_or(&[][..], Vec::as_slice);
        // Per measure, pure functions of the measure: cacheable.
        let cols: Vec<columns::MeasureColumns> =
            (0..n).map(|i| columns::columns_with_ties(piece, i, &notated.measures[i], font, links)).collect();
        let cols_start: Vec<Option<columns::MeasureColumns>> = (0..n)
            .map(|i| {
                columns::line_start_notation(piece, i, &notated.measures[i])
                    .map(|mn| columns::columns_with_ties(piece, i, &mn, font, links))
            })
            .collect();
        let pref: Vec<spacing::Prefatory> = (0..n).map(|i| spacing::prefatory(piece, notated, i, font)).collect();
        let labels = [labels::Labels::new(piece, font, false), labels::Labels::new(piece, font, true)];
        // The width of the music on a line that starts with measure `i`: what a text over it can
        // take on one line.
        let widths = match &opts.view {
            View::Endless => [f32::INFINITY; 2],
            View::Pages(setup) => {
                let pm = PageMetrics::from_setup(setup, opts.staff_space_mm);
                line_widths(&pm, &labels)
            }
        };
        let text_room = |i: usize| (widths[usize::from(i > 0)] - pref[i].line_start.width - TEXT_ROOM_PAD).max(MIN_LINE_WIDTH);
        // The spanners by the measure they start in, for [`marks::edge_rods`].
        let all_spans = marks::spanners(piece);
        let mut spans: Vec<Vec<marks::Spanner>> = vec![Vec::new(); n];
        for sp in &all_spans {
            if let Some(list) = spans.get_mut(sp.start.0) {
                list.push(*sp);
            }
        }
        // `mid_line`: with the room that only a bar line before the measure asks for; `rules`:
        // which rules after a dot it keeps ([`spacing::DotRules`]); `texts`: with the room that
        // keeps dynamics and texts in one row.
        let build_with = |i: usize, c: &columns::MeasureColumns, mid_line: bool, rules: spacing::DotRules, texts: bool| {
            let next = (i + 1 < n).then(|| (&cols[i + 1], &piece.measures[i + 1]));
            let mut sp = spacing::measure_spacing_with(c, &piece.measures[i], next, font, opts.spacing, rules);
            // Room for the rows of dynamics and texts ([`marks::lane_rods`]) and for
            // syllables ([`lyrics::rods`]).
            if texts {
                spacing::add_rods(&mut sp, &marks::lane_rods(piece, i, c, text_room(i), font));
            }
            let trill_rods = trills::rods(piece, i, c, trills_at(i), font);
            spacing::add_rods_with(&mut sp, &trill_rods.between, 0.0);
            spacing::add_edge_rods(&mut sp, &trill_rods.starts, &trill_rods.ends, 0.0);
            glissandi::space(&mut sp, i, c, &glissandi, font);
            // Room for ornaments and fermatas of neighbouring notes in one row, clear of the
            // bar lines ([`marks::script_rods`]).
            let scripts = marks::script_rods(piece, i, c, font);
            spacing::add_rods(&mut sp, &scripts.between);
            spacing::add_edge_rods(&mut sp, if mid_line { &scripts.starts } else { &[] }, &scripts.ends, 0.0);
            spacing::add_rods_with(&mut sp, &lyrics::rods(piece, i, c, font), lyrics::ROD_BREATH);
            spacing::add_edge_rods(&mut sp, &lyrics::start_rods(piece, i, c, font), &[], lyrics::ROD_BREATH);
            spacing::add_rods_with(&mut sp, &beams::knee_rods(&notated.measures[i], c), 0.0);
            // Room for a tie that stops before the signs of its end head ([`ties::rods`]).
            spacing::add_rods_with(&mut sp, &ties::rods(piece, i, &notated.measures[i], c, links, font.defaults()), 0.0);
            // Dynamics clear of the bar lines through their gap, and the least length of a
            // hairpin that ends with the measure ([`marks::edge_rods`]).
            let edge = marks::edge_rods(piece, i, c, next.map(|x| x.0), &spans[i], font);
            spacing::add_edge_rods(&mut sp, if mid_line { &edge.starts } else { &[] }, &edge.ends, 0.0);
            spacing::add_edge_rods(&mut sp, &[], &edge.tails, spacing::BREATH);
            // Room for the hairpins on spacers between columns ([`marks::spacer_rods`]).
            let pins = marks::spacer_rods(piece, i, c, next.map(|x| x.0), &all_spans, font);
            spacing::add_rods(&mut sp, &pins.between);
            spacing::add_edge_rods(&mut sp, &pins.starts, &pins.ends, spacing::BREATH);
            // Room for breath marks and caesuras before the next note or the bar line
            // ([`marks::breath_rods`]).
            let breaths = marks::breath_rods(piece, i, c, font);
            spacing::add_rods(&mut sp, &breaths.between);
            spacing::add_edge_rods(&mut sp, &[], &breaths.ends, spacing::BREATH);
            // Room for the texts at the measure's end inside it ([`marks::bar_mark_rods`]).
            spacing::add_edge_rods(&mut sp, &[], &marks::bar_mark_rods(piece, i, font), 0.0);
            sp
        };
        let build = |i: usize, c: &columns::MeasureColumns, mid_line: bool, rules: spacing::DotRules| build_with(i, c, mid_line, rules, true);
        // A bar too wide for its line at its rods lets the dots' white give way, and the room
        // that keeps its texts in one row: they stand in several rows then, inside the line.
        let spacing_of = |i: usize, c: &columns::MeasureColumns, mid_line: bool| {
            let mut sp = build(i, c, mid_line, spacing::DotRules::Both);
            let wide = sp.force.min_width() > TOO_WIDE * text_room(i);
            if spacing::has_dots(c) || wide {
                spacing::give_way(&mut sp, &build_with(i, c, mid_line, spacing::DotRules::WhiteOnly, !wide));
            }
            sp
        };
        let mut spc: Vec<spacing::MeasureSpacing> = (0..n).map(|i| spacing_of(i, &cols[i], true)).collect();
        // Room at a measure's end that keeps its last dynamics and texts in one row with the
        // next measure's ([`marks::joint_rods`]), the same in all its spacings.
        let rows: Vec<Vec<marks::RowItem>> = (0..n).map(|i| marks::row_items(piece, i, &cols[i], &all_spans, text_room(i), font)).collect();
        let gaps: Vec<f32> = (0..n)
            .map(|i| spc[i].bar_width + pref.get(i + 1).map_or(0.0, |p| p.mid_before.width + p.mid_after.width))
            .collect();
        let joints: Vec<Vec<marks::JointRod>> = (0..n).map(|i| marks::joint_rods(i, &rows, &spc, &gaps)).collect();
        let joined = |i: usize, mut sp: spacing::MeasureSpacing| {
            for r in &joints[i] {
                spacing::add_edge_rods(&mut sp, &[], &[(r.from, r.least)], r.natural - r.least);
            }
            sp
        };
        for (i, sp) in spc.iter_mut().enumerate().filter(|(i, _)| !joints[*i].is_empty()) {
            *sp = joined(i, sp.clone());
        }
        let spacing_of = |i: usize, c: &columns::MeasureColumns, mid_line: bool| joined(i, spacing_of(i, c, mid_line));
        // A measure that starts a line has no bar line before it: its own spacing where that
        // differs.
        let start_of = |i: usize, spc: &[spacing::MeasureSpacing], sp: spacing::MeasureSpacing| {
            (cols_start[i].is_some() || sp != spc[i]).then_some(sp)
        };
        let spc_start: Vec<Option<spacing::MeasureSpacing>> =
            (0..n).map(|i| start_of(i, &spc, spacing_of(i, cols_start[i].as_ref().unwrap_or(&cols[i]), false))).collect();
        // Without the rules after a dot but the white before a sign: a measure without dots is
        // spaced the same. A bar too wide for its line there gives that white way too.
        let plain = cols.iter().any(spacing::has_dots).then(|| {
            let neither = |i: usize, c: &columns::MeasureColumns, mid_line: bool| {
                let mut sp = build(i, c, mid_line, spacing::DotRules::Signs);
                let wide = sp.force.min_width() > TOO_WIDE * text_room(i);
                spacing::give_way(&mut sp, &build_with(i, c, mid_line, spacing::DotRules::Neither, !wide));
                joined(i, sp)
            };
            let dotted = |i: usize| spacing::has_dots(&cols[i]);
            let spc_plain: Vec<spacing::MeasureSpacing> =
                (0..n).map(|i| if dotted(i) { neither(i, &cols[i], true) } else { spc[i].clone() }).collect();
            let start_plain: Vec<Option<spacing::MeasureSpacing>> = (0..n)
                .map(|i| {
                    if dotted(i) {
                        start_of(i, &spc_plain, neither(i, cols_start[i].as_ref().unwrap_or(&cols[i]), false))
                    } else {
                        spc_start[i].clone()
                    }
                })
                .collect();
            (spc_plain, start_plain)
        });
        let reach: Vec<Vec<(breaking::ReachFrom, f32)>> = (0..n).map(|i| {
            let mut reach = marks::line_end_reach(piece, i, &cols[i], text_room(i), font);
            reach.extend(trills::reach(i, &cols[i], trills_at(i), font));
            reach
        }).collect();
        let reach_max = reach.iter().flatten().map(|r| r.1).fold(0.0, f32::max);
        let ottavas = ottavas::prepare(piece);
        Prepared { glissandi, cols, spc, cols_start, spc_start, plain, pref, labels, reach, reach_max, ottavas }
    }

    fn items(&self) -> Vec<breaking::BreakItem<'_>> {
        self.items_of(&self.spc, &self.spc_start)
    }

    /// The break items of the spacing without the rules after a dot, where it differs.
    fn plain_items(&self) -> Option<Vec<breaking::BreakItem<'_>>> {
        self.plain.as_ref().map(|(spc, start)| self.items_of(spc, start))
    }

    fn items_of<'s>(&'s self, spc: &'s [spacing::MeasureSpacing], spc_start: &'s [Option<spacing::MeasureSpacing>]) -> Vec<breaking::BreakItem<'s>> {
        (0..self.cols.len())
            .map(|i| breaking::BreakItem {
                body: &spc[i].force,
                start_body: spc_start[i].as_ref().map(|s| &s.force),
                bar: spc[i].bar_width,
                bar_line_end: spc[i].line_end_bar_width,
                mid: self.pref[i].mid_before.width + self.pref[i].mid_after.width,
                header: self.pref[i].line_start.width,
                trailer: self.pref[i].line_end_before.width + self.pref[i].line_end_after.width,
                spacing: Some(&spc[i]),
                start_spacing: spc_start[i].as_ref(),
                reach: &self.reach[i],
                reach_max: self.reach_max,
            })
            .collect()
    }

    /// Widths of the first line and of the others on a page.
    fn widths(&self, pm: &PageMetrics) -> [f32; 2] {
        line_widths(pm, &self.labels)
    }
}

/// Widths of the first line and of the others on a page.
fn line_widths(pm: &PageMetrics, labels: &[labels::Labels; 2]) -> [f32; 2] {
    let w = pm.line_width();
    indents(pm, labels).map(|i| (w - i).max(MIN_LINE_WIDTH))
}

/// What the bar line and the white around the notes take of a line beside its header, about:
/// a text that starts at the line's first note has the rest.
const TEXT_ROOM_PAD: f32 = 2.0;
/// A bar whose rods take this share of its line may not fit it with the texts that reach past
/// its end: only there is its spacing without the room for rows of texts asked for.
const TOO_WIDE: f32 = 0.5;

/// The cheapest line breaks for a paged view (all measures on one line for the endless view),
/// for tests and reports. [`layout`] starts from these and may take one or two lines fewer
/// when that saves pages ([`PAGE_COST`]).
pub fn line_breaks(piece: &Piece, notated: &Notated, font: &Font, opts: &Options) -> Vec<breaking::Line> {
    let n = piece.measures.len().min(notated.measures.len());
    if n == 0 {
        return Vec::new();
    }
    let prep = Prepared::new(piece, notated, font, opts, n, &ties::collect(piece, notated, n), &trills::collect(piece));
    let items = prep.items();
    match &opts.view {
        View::Endless => vec![breaking::natural_line(&items, 0, n - 1)],
        View::Pages(setup) => {
            let pm = PageMetrics::from_setup(setup, opts.staff_space_mm);
            let [first, width] = prep.widths(&pm);
            match &opts.previous_breaks {
                Some(prev) => breaking::break_lines_sticky(&items, first, width, prev, breaking::STICKY_PENALTY),
                None => breaking::break_lines(&items, first, width),
            }
        }
    }
}

/// Lays out a whole piece. `notated` must come from [`crate::notation::notate`] on the same
/// piece. Never panics on a valid IR; measures beyond either list are ignored.
pub fn layout(piece: &Piece, notated: &Notated, font: &Font, opts: &Options) -> Engraving {
    layout_report(piece, notated, font, opts).0
}

/// [`layout`], and what the fit found when [`Options::fit`] is set on a paged view: the size
/// engraved, whether it fits, how many engravings it took. A score that does not fit even at
/// the fit's floor is engraved at the floor as a fixed size is, with a warning `layout.fit`.
pub fn layout_report(piece: &Piece, notated: &Notated, font: &Font, opts: &Options) -> (Engraving, Option<fit::FitOutcome>) {
    let o = layout_outcome(piece, notated, font, opts, None);
    (o.engraving, o.fit)
}

/// What [`layout_outcome`] found.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub engraving: Engraving,
    /// The fit's result ([`layout_report`]).
    pub fit: Option<fit::FitOutcome>,
    /// What the larger-paper notice says; `None` when the engraving fits, for the strip, and
    /// when no paper was given.
    pub advice: Option<fit::Advice>,
    /// The papers engraved for the advice, in order, each with the engravings it took: the
    /// view's own paper only when it was engraved again, a larger paper only when it was tried
    /// (not skipped by [`fit::TRY_SHARE`]). Empty without advice.
    pub probed: Vec<(paper::Paper, u32)>,
}

/// [`layout_report`], and with `paper` (the paper of the view, for a paged view) the advice on a
/// paged engraving that does not fit, judged on the view's paper (only when fit is off) and then
/// on each larger paper in turn (`advise`). The engraving itself is the same with or without
/// `paper`.
pub fn layout_outcome(piece: &Piece, notated: &Notated, font: &Font, opts: &Options, paper: Option<paper::Paper>) -> Outcome {
    let shared = Shared::new(piece, notated, font, opts);
    let mm = if opts.staff_space_mm > 0.0 { opts.staff_space_mm } else { 1.75 };
    let (laid, mm, fit_outcome) = match (&opts.view, &opts.fit) {
        (View::Pages(_), Some(f)) => {
            let probe = Options { previous_breaks: None, ..opts.clone() };
            let found = fit::search(mm, f.min_mm, |mm| {
                let laid = shared.layout_at(&probe, mm);
                let verdict = fit::Verdict::of(&laid.short, &laid.wide);
                (laid, verdict)
            });
            let mm = fit::mm_of(found.size);
            let mut laid = found.value;
            if !found.fits {
                laid.warnings.extend(fit::warning(&laid.short, &laid.wide, mm));
            }
            let outcome = fit::FitOutcome { fits: found.fits, staff_space_mm: mm, engravings: found.engravings };
            (laid, mm, Some(outcome))
        }
        _ => (shared.layout_at(opts, mm), mm, None),
    };
    let (advice, probed) = match (&opts.view, paper) {
        (View::Pages(_), Some(paper)) if !laid.short.is_empty() || !laid.wide.is_empty() => {
            let (advice, probed) = advise(&shared, opts, &laid, mm, paper);
            (Some(advice), probed)
        }
        _ => (None, Vec::new()),
    };
    Outcome { engraving: shared.engraving(laid, mm), fit: fit_outcome, advice, probed }
}

/// The advice on `laid`, a paged engraving at `mm` on `paper` that does not fit
/// ([`layout_outcome`]), and the papers engraved for it ([`Outcome::probed`]).
///
/// A paper holds the score when the click's fit would fit it there: with the set size as the
/// largest and the floor `min(`[`fit::FIT_MIN_MM`]`, set size)`, on the 0.01 mm grid.
/// - With every staff shown, one engraving at the floor judges that: no short page and no wide
///   line (the fit reaches that engraving at the latest). A larger paper whose estimated size is
///   below [`fit::TRY_SHARE`] of the floor is skipped without engraving.
/// - With hiding, the line breaks decide which staves a system shows, so a paper that fails at
///   the floor can hold at a larger size, and the estimate does not carry from one paper to
///   another. The judge there is the fit's own search on that paper, the one the click starts,
///   and no paper is skipped.
fn advise(shared: &Shared, opts: &Options, laid: &Laid, mm: f32, paper: paper::Paper) -> (fit::Advice, Vec<(paper::Paper, u32)>) {
    let set = if opts.staff_space_mm > 0.0 { opts.staff_space_mm } else { 1.75 };
    let floor_size = fit::grid(fit::FIT_MIN_MM).min(fit::grid(set));
    let floor = fit::mm_of(floor_size);
    let searching = opts.hide_empty != visibility::HideEmpty::Off;
    // The larger papers are turned as the view's page is.
    let landscape = matches!(&opts.view, View::Pages(p) if p.width_mm > p.height_mm);
    let mut probed = Vec::new();
    // Whether `p` holds the score, and the estimated factor on the floor (1 when searching).
    let mut holds = |p: paper::Paper| {
        let o = Options { view: View::Pages(p.oriented(landscape)), previous_breaks: None, warn_overfull_width: false, ..opts.clone() };
        if searching {
            let found = fit::search(set, fit::FIT_MIN_MM, |at| {
                let there = shared.layout_at(&o, at);
                ((), fit::Verdict::of(&there.short, &there.wide))
            });
            probed.push((p, found.engravings));
            (found.fits, 1.0)
        } else {
            let there = shared.layout_at(&o, floor);
            probed.push((p, 1));
            let verdict = fit::Verdict::of(&there.short, &there.wide);
            (verdict.fits, verdict.factor)
        }
    };
    // `laid` already answers for this paper when it is that judgement: with every staff shown,
    // an engraving at the floor exactly; with hiding, a fit whose search is the click's.
    let reuse = if searching {
        opts.fit.is_some_and(|f| fit::grid(f.min_mm).min(fit::grid(set)) == floor_size)
    } else {
        mm == floor
    };
    let (here, factor) = if reuse { (false, fit::Verdict::of(&laid.short, &laid.wide).factor) } else { holds(paper) };
    if here {
        return (fit::Advice::FitHolds, probed);
    }
    let needs = floor * factor;
    // How much larger a paper is: along the side that grows more.
    let share = |p: paper::Paper| {
        let ((w, h), (w0, h0)) = (p.size_mm(), paper.size_mm());
        (w / w0).max(h / h0)
    };
    for &p in paper.larger() {
        if !searching && needs * share(p) < floor * fit::TRY_SHARE {
            continue;
        }
        if holds(p).0 {
            return (fit::Advice::Larger(Some(p)), probed);
        }
    }
    (fit::Advice::Larger(None), probed)
}

/// `layout.unterminated`: one warning per slur, trill span, hairpin or spelled-out crescendo of `piece` that
/// nothing ends, paired as the drawing pairs them ([`slurs::pairs`], [`marks::spanners`]): such a
/// slur is not drawn, a hairpin or crescendo stops at the bar line of its own measure, and
/// a trill extends to the last bar line. `at` is
/// the bar variable of its start (`stream.label`). For the source's own IR, before combining, so
/// every view and setting warns alike.
pub fn unterminated(piece: &Piece) -> Vec<crate::Error> {
    let mut found: Vec<((usize, usize, usize), &'static str)> = Vec::new();
    for (_, start, end) in slurs::pairs(piece) {
        if end.is_none() {
            found.push((start, "a slur is never closed and is not drawn; close it with )"));
        }
    }
    for s in marks::spanners(piece) {
        if s.end.is_none() {
            let (k, vi, ei, _) = s.start;
            found.push(((k, vi, ei), "a crescendo or diminuendo is never ended and stops at its bar line; end it with \\! or a dynamic"));
        }
    }
    for tr in trills::collect(piece).iter().filter(|tr| tr.end.is_none()) {
        found.push(((tr.start.measure, tr.start.voice, tr.start.event),
            "a trill span is never ended and reaches the final bar line; end it with \\stopTrillSpan"));
    }
    found.sort_by_key(|f| f.0);
    found
        .into_iter()
        .map(|((k, vi, ei), message)| {
            let src = &piece.measures[k].voices[vi].events[ei].src;
            crate::Error::new("layout.unterminated", message).at(format!("{}.{}", src.stream, src.label))
        })
        .collect()
}

/// What every engraving of a piece shares whatever its page and staff size (spacing, staff
/// distances and names are in staff spaces): the element tables, the per-measure columns,
/// spacing and prefatory items, the names, the tie links and which staves each system may show
/// ([`Options::hide_empty`]). Built once; a fit engraves from it at several sizes
/// ([`Shared::layout_at`]).
pub struct Shared<'a> {
    piece: &'a Piece,
    notated: &'a Notated,
    font: &'a Font,
    n: usize,
    elements: Vec<Element>,
    table: ElementTable,
    events: EventTable,
    prep: Prepared,
    links: Vec<ties::TieLink>,
    spanners: Vec<marks::Spanner>,
    trills: Vec<trills::Trill>,
    visibility: visibility::Visibility,
}

/// One engraving's pages from [`Shared::layout_at`], with what does not fit.
#[derive(Debug, Clone)]
pub struct Laid {
    pub pages: Vec<crate::scene::Page>,
    pub warnings: Vec<crate::Error>,
    /// Pages whose lone system is taller than the page at its least distances.
    pub short: Vec<pages::PageShort>,
    /// Systems wider than their line.
    pub wide: Vec<fit::LineShort>,
}

impl<'a> Shared<'a> {
    pub fn new(piece: &'a Piece, notated: &'a Notated, font: &'a Font, opts: &Options) -> Shared<'a> {
        let n = piece.measures.len().min(notated.measures.len());
        let (elements, table, events) = element_table(piece, n);
        let links = ties::collect(piece, notated, n);
        let trills = trills::collect(piece);
        let prep = Prepared::new(piece, notated, font, opts, n, &links, &trills);
        let spanners = marks::spanners(piece);
        let visibility = visibility::Visibility::new(piece, opts.hide_empty);
        Shared { piece, notated, font, n, elements, table, events, prep, links, spanners, trills, visibility }
    }

    /// Lays the piece out at `mm` millimetres per staff space, with the view, breaks and
    /// warnings of `opts` (its own staff size, fit and hiding are not read: hiding is
    /// [`Shared::new`]'s).
    pub fn layout_at(&self, opts: &Options, mm: f32) -> Laid {
        let (piece, prep, n) = (self.piece, &self.prep, self.n);
        let items = prep.items();
        let ctx = system::Context {
            piece,
            notated: self.notated,
            font: self.font,
            cols: &prep.cols,
            spacing: &prep.spc,
            cols_start: &prep.cols_start,
            spacing_start: &prep.spc_start,
            line_first: None,
            top: 0,
            bottom: piece.staves.len().saturating_sub(1),
            visibility: &self.visibility,
            pref: &prep.pref,
            elements: &self.table,
            events: &self.events,
            ties: &self.links,
            glissandi: &prep.glissandi,
            ottavas: &prep.ottavas,
            spanners: &self.spanners,
            trills: &self.trills,
            labels: [&prep.labels[0], &prep.labels[1]],
        };
        match &opts.view {
            View::Endless => {
                let blocks = if n == 0 {
                    Vec::new()
                } else {
                    let line = breaking::natural_line(&items, 0, n - 1);
                    vec![system::draw(&ctx, &line, 0)]
                };
                Laid { pages: pages::endless(blocks), warnings: Vec::new(), short: Vec::new(), wide: Vec::new() }
            }
            View::Pages(setup) => {
                let pm = PageMetrics::from_setup(setup, mm);
                let plain_items = prep.plain_items();
                let plain = prep.plain.as_ref().map(|(spc, start)| system::Context { spacing: spc, spacing_start: start, ..ctx });
                let without = plain.as_ref().zip(plain_items.as_deref());
                let blocks = paged_systems(&ctx, &items, without, prep, &pm, opts);
                let widths = prep.widths(&pm);
                // (system, bars, excess, line width) of every system wider than its line.
                let wide: Vec<(usize, (u32, u32), f32, f32)> = blocks
                    .iter()
                    .enumerate()
                    .filter_map(|(k, b)| {
                        let target = widths[usize::from(k > 0)];
                        (b.width > target + WIDE_TOLERANCE).then_some((k, b.labels, b.width - target, target))
                    })
                    .collect();
                let (pages, mut warnings, short) = pages::paginate_report(blocks, &pm, &piece.header, indents(&pm, &prep.labels));
                let page_of = |system: usize| {
                    let mut seen = 0;
                    pages.iter().position(|p| {
                        seen += p.systems.len();
                        system < seen
                    })
                };
                let wide: Vec<fit::LineShort> = wide
                    .into_iter()
                    .map(|(system, (first, last), excess_sp, target_sp)| {
                        let page = page_of(system).unwrap_or(0);
                        if opts.warn_overfull_width {
                            warnings.push(
                                crate::Error::new(
                                    "layout.overfull_width",
                                    format!(
                                        "the system of bars {first}-{last} is {excess_sp:.1} sp wider than its line of {target_sp:.1} sp: a bar does not fit the line even at its least widths"
                                    ),
                                )
                                .at(format!("page {}", page + 1)),
                            );
                        }
                        fit::LineShort { system, page, excess_sp, target_sp }
                    })
                    .collect();
                Laid { pages, warnings, short, wide }
            }
        }
    }

    /// The engraving of `laid`, engraved at `mm`.
    fn engraving(self, laid: Laid, mm: f32) -> Engraving {
        Engraving { pages: laid.pages, elements: self.elements, staff_space_mm: mm, warnings: laid.warnings }
    }
}

/// How much wider than its line a system may come out of breaking before it counts as wide
/// (sp): the tolerance of the line width check (`checks.rs`, `system.width`).
pub const WIDE_TOLERANCE: f32 = 0.05;

/// Cost of a page against the costs of line breaking ([`breaking::Breaks::cost`]): a set of
/// breaks with fewer lines that needs fewer pages is taken when it costs less than this more per
/// page saved. About one line squeezed by 55 % of its white space ([`breaking::force_cost`]
/// 3.7), so no line is squeezed much beyond that to save a page. In an orchestral score, where
/// a system fills a page, a page fewer is worth lines squeezed that hard: one such score takes
/// 6, 5 and 5 measures on three pages (forces -0.52, -0.39, -0.15; extra cost 3.1) instead of 4, 5,
/// 4 and a ragged 3 on four.
pub const PAGE_COST: f32 = 4.0;
/// What a page costs whose staves move together to their least distances ([`set_cost`]): a
/// page. Staves at their least distances crowd the marks and ledger lines between them as
/// plainly as a page turn too many costs, so lines are squeezed to keep them apart about as
/// hard as to save a page.
pub const MOVE_COST: f32 = PAGE_COST;
/// How that cost grows with the share of their room the staves give ([`set_cost`]): with its
/// square, as a line's cost grows with the square of its force. A slight move costs next to
/// nothing (a tenth of the room a hundredth of [`MOVE_COST`]), half the room a quarter: the
/// white between the staves is then a fifth narrower, which the eye sees. With the cube, a
/// title page of four systems whose staves move half way stands beside a page of three for
/// lines a little cheaper (a score at 1.79 mm); below 1.5, `m3/labels-short.ly`
/// at 2.45 mm squeezes a line past [`breaking::TIGHT_FORCE`] to keep its staves from a move of a
/// fifth of their room.
pub const MOVE_POWER: i32 = 2;
/// How much more a squeeze of a page's distances counts than a spread of the same size when
/// pages are compared ([`set_cost`]): a gap gives at most [`pages::MAX_SQUEEZE`] where it may
/// spread [`pages::MAX_EXTRA_GAP`], staves give a space or two where they may spread
/// [`pages::MAX_EXTRA_STAFF`], so a squeeze goes about three times as far toward its limit; and
/// a squeezed page crowds its marks and ledger lines where a spread one only loosens its grey,
/// twice as hard. Below about 5.6 a page of five systems at their least gaps stands among pages
/// of four for lines a little cheaper (`m4/pages-crowded-among-loose.ly` at 3.0 mm); above
/// about 6.6 a title page that holds two systems for its title block, beside pages of three at
/// their least gaps, loses to every page spread to its caps (`m4/pages-staves-squeezed.ly` at
/// 1.94 mm).
pub const SQUEEZE_WEIGHT: f32 = 6.0;
/// The difference between the loosest and the tightest page of a breaking ([`set_cost`], in
/// sp a distance, a squeeze weighed as above) that costs a page: a page whose systems stand at
/// their least gaps and whose staves move a little (about -1 sp a distance) beside one at its
/// plain distances, or a title page holding one system with half the page white beside full
/// pages. Below about 6.75 the title page of `m4/pages-staves-squeezed.ly` at 1.94 mm loses as
/// under [`SQUEEZE_WEIGHT`]; above about 7.15 the title page of a cello sonata movement at
/// 2.8 mm is left two systems spread to their caps rather than three at their least distances,
/// and above about 7.5 the page of five systems of `m4/pages-crowded-among-loose.ly` at 3.0 mm
/// stands.
pub const UNEVEN_SPAN: f32 = 7.0;
/// How the cost of unevenness grows with that difference ([`set_cost`]): with its fourth power,
/// so pages that differ a little cost next to nothing (half of [`UNEVEN_SPAN`] a sixteenth of a
/// page: a title page spread for its title block beside full pages) and one page crowded or
/// left half white among the others costs a page and more. With the square, a title page of
/// one system and half the page white costs too little against two systems moved together
/// (two scores at 2.8 mm).
pub const UNEVEN_POWER: i32 = 4;
/// The most unevenness costs ([`set_cost`]): three pages, what a line squeezed by about three
/// quarters of its white space costs ([`breaking::force_cost`]), where its notes nearly touch:
/// a line squeezed further to even out the pages reads worse than the uneven pages
/// (`m4/pages-title-page-shared.ly` at 2.0 mm would take one at -0.78). A title page of one
/// system and half the page white is uneven against every breaking of a piece of tall systems,
/// so the most must leave room above it for a page crowded among the others to cost more than
/// its lines save (a score at 3.0 mm needs about 1.4 pages).
pub const UNEVEN_MOST: f32 = 3.0 * PAGE_COST;
/// How many lines fewer than the free optimum [`paged_systems`] tries.
pub const FEWER_LINES: usize = 2;

/// A set of line breaks weighed by [`paged_systems`]: its line cost, the pages it takes as they
/// come out ([`pages::count`]: staves moved together where that saves a page), how each of them
/// is set, and its systems.
struct Weighed<'a> {
    cost: f32,
    pages: usize,
    loads: Vec<pages::PageLoad>,
    blocks: Vec<system::SystemBlock<'a>>,
}

impl Weighed<'_> {
    /// The cost with the pages as they come out: it decides how many pages.
    fn total(&self) -> f32 {
        self.cost + PAGE_COST * self.pages as f32
    }

    /// [`Weighed::total`] with what its pages cost for how they are set ([`set_cost`]): it
    /// decides among the breakings that come out on as many pages.
    fn weighed(&self) -> f32 {
        self.total() + set_cost(&self.loads)
    }
}

/// What a breaking's pages cost for how they are set, beside their number: each page that moves
/// its staves together [`MOVE_COST`] times the [`MOVE_POWER`]th power of the share of their
/// room they give, and the pages' unevenness. Each page is as loose as the room its distances
/// between neighbouring staves (from one system to the next and inside each system) have
/// beyond their plain lengths, per distance: what they spread and the white left at the foot of
/// a page before the last, or what they squeeze, counted [`SQUEEZE_WEIGHT`] times. The loosest
/// page against the tightest, the title page among them, costs [`PAGE_COST`] times the
/// [`UNEVEN_POWER`]th power of their difference in [`UNEVEN_SPAN`]s, at most [`UNEVEN_MOST`].
/// Lines past [`breaking::TIGHT_FORCE`] cost what the line breaker gives them; nothing else
/// holds them back.
fn set_cost(loads: &[pages::PageLoad]) -> f32 {
    let moved: f32 = loads.iter().map(|l| MOVE_COST * l.moved.powi(MOVE_POWER)).sum();
    let looseness = loads.iter().filter(|l| l.distances > 0).map(|l| {
        let change = if l.change < 0.0 { SQUEEZE_WEIGHT * l.change } else { l.change };
        (change + l.white) / l.distances as f32
    });
    let (lo, hi) = looseness.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let uneven = if hi > lo { (PAGE_COST * ((hi - lo) / UNEVEN_SPAN).powi(UNEVEN_POWER)).min(UNEVEN_MOST) } else { 0.0 };
    moved + uneven
}

/// Which of these breakings [`paged_systems`] keeps: of those that come out on the pages of the
/// least [`Weighed::total`], the one of the least [`Weighed::weighed`]. The pages come first, as
/// a page turn more costs the reader more than how the pages are set; the lines and how the
/// pages are set then decide among as many pages. 0 when there is none.
fn keep(weighed: &[Weighed]) -> usize {
    let Some(pages) = weighed.iter().min_by(|a, b| a.total().total_cmp(&b.total())).map(|w| w.pages) else { return 0 };
    weighed
        .iter()
        .enumerate()
        .filter(|(_, w)| w.pages == pages)
        .min_by(|(_, a), (_, b)| a.weighed().total_cmp(&b.weighed()))
        .map_or(0, |(k, _)| k)
}

/// The systems of a paged view: the cheapest line breaks, or breaks with one or two lines fewer
/// (page breaking works on drawn systems, so the breaker alone cannot see pages), weighed in two
/// steps ([`keep`]). The pages first: the least line cost plus [`PAGE_COST`] for each page as
/// the pages come out ([`pages::count`]: staves moved together where that saves a page), so
/// fewer lines that save a page for less than [`PAGE_COST`] are taken, and a breaking that saves
/// a page only by moving staves together is not passed over for one that ties with it with the
/// staves where they are. Then, among the breakings on that many pages, one sum: their line cost
/// and what their pages cost for how they are set ([`set_cost`]), staves moved together and one
/// page tighter than another, the title page included. Every term counts in every case: a slight
/// move costs next to nothing, staves at their least distances about a page, a page crowded
/// beside loose ones up to three more, and pages that differ a little nothing worth a tighter
/// line.
///
/// The rules after a dot ([`spacing::DotRules`]) cost no page, but for the white before a
/// sign: where breaks with fewer lines take fewer pages than the best breaks with every rule,
/// for less than [`PAGE_COST`] a page when both sides are weighed with that white alone
/// (`without`: the context and break items of [`Prepared::plain`]), those breaks are taken,
/// and each of their lines keeps the rules where it is squeezed by no more than
/// [`breaking::TIGHT_FORCE`] with them; the others keep the white before a sign only. Such
/// breaks have one or two lines fewer than the cheapest breaks with every rule, or as many as
/// the cheapest breaks with that white alone or one or two fewer, where the rules widen the
/// bars so much that those have fewer lines still.
fn paged_systems<'a>(
    ctx: &system::Context<'a>,
    items: &[breaking::BreakItem],
    without: Option<(&system::Context<'a>, &[breaking::BreakItem])>,
    prep: &Prepared,
    pm: &PageMetrics,
    opts: &Options,
) -> Vec<system::SystemBlock<'a>> {
    let [first, width] = prep.widths(pm);
    let (prev, penalty): (&[usize], f32) = match &opts.previous_breaks {
        Some(p) => (p, breaking::STICKY_PENALTY),
        None => (&[], 0.0),
    };
    // A line is the same system in every set of breaks it appears in (its force depends only
    // on its measures, its width and whether it keeps the rules after a dot): drawn once.
    let drawn: std::cell::RefCell<std::collections::HashMap<(usize, usize, bool, bool), system::SystemBlock<'a>>> = Default::default();
    // Lines, each with whether it gives up the rules after a dot.
    let draw = |lines: &[(breaking::Line, bool)]| -> Vec<system::SystemBlock<'a>> {
        let key = |k: usize, (l, plain): &(breaking::Line, bool)| (l.first, l.last, k == 0, *plain);
        let mut drawn = drawn.borrow_mut();
        let new: Vec<_> = lines.iter().enumerate().filter(|(k, line)| !drawn.contains_key(&key(*k, line))).collect();
        // Each system depends on its line alone.
        let blocks = crate::cores::map(&new, |(k, (l, plain))| {
            system::draw(if *plain { without.map_or(ctx, |w| w.0) } else { ctx }, l, *k)
        });
        for ((k, line), block) in new.iter().zip(blocks) {
            drawn.insert(key(*k, line), block);
        }
        lines.iter().enumerate().map(|(k, line)| drawn[&key(k, line)].clone()).collect()
    };
    let keeping = |lines: &[breaking::Line]| -> Vec<(breaking::Line, bool)> { lines.iter().map(|l| (*l, false)).collect() };
    let Some(free) = breaking::breaks(items, first, width, prev, penalty, None) else { return Vec::new() };
    let ind = indents(pm, &prep.labels);
    let header = &ctx.piece.header;
    let blocks = draw(&keeping(&free.lines));
    let heights = pages::heights(&blocks, pm, ind);
    // The pages as they come out (staves move together where that saves a page) and how each is
    // set.
    let weigh = |cost: f32, blocks: Vec<system::SystemBlock<'a>>| -> Weighed<'a> {
        let count = pages::count(&blocks, pm, header, ind);
        Weighed { cost, pages: count.pages, loads: count.loads, blocks }
    };
    let pages_plain = pages::plan(&heights, pm, header).len();
    if pages_plain < 2 {
        return blocks;
    }
    let squeezable = pages::squeezable(&blocks, &heights);
    // The cheapest breaks with every rule, weighed; their pages as they come out.
    let mut rules = vec![weigh(free.cost, blocks)];
    let pages_now = rules[0].pages;
    // Systems of the mean height, to see whether fewer of them could need fewer pages.
    let k = heights.len() as f32;
    let mean = pages::SystemHeight {
        above: heights.iter().map(|h| h.above).sum::<f32>() / k,
        below: heights.iter().map(|h| h.below).sum::<f32>() / k,
        lines_bottom: heights.iter().map(|h| h.lines_bottom).sum::<f32>() / k,
        x: pm.left,
        stretch: heights[0].stretch.clone(),
        squeeze: 0.0,
        sky: None,
    };
    let estimate = |count: usize| pages::plan(&vec![mean.clone(); count], pm, header).len();
    let baseline = estimate(free.lines.len());
    // The systems drawn without their `fewer` tallest: fewer lines are about as tall as these,
    // and their own skylines let them nest where boxes of the mean height do not.
    let mut tallest: Vec<usize> = (0..heights.len()).collect();
    tallest.sort_by(|&a, &b| (heights[b].above + heights[b].below).total_cmp(&(heights[a].above + heights[a].below)));
    let without_tallest = |fewer: usize, heights: &[pages::SystemHeight]| {
        let kept: Vec<pages::SystemHeight> =
            heights.iter().enumerate().filter(|(i, _)| !tallest[..fewer].contains(i)).map(|(_, h)| h.clone()).collect();
        pages::plan(&kept, pm, header).len()
    };
    // Whether `count` lines could take fewer pages, by any guess: with the staves where they
    // are, or moved together.
    let could_save = |count: usize| {
        let fewer = free.lines.len() - count;
        estimate(count) < baseline || without_tallest(fewer, &heights) < pages_plain || without_tallest(fewer, &squeezable) < pages_now
    };
    // The cheapest breaks with the white before a sign as the only rule after a dot, against
    // which breaks with fewer lines are weighed so; found when first needed.
    let free_plain = std::cell::OnceCell::new();
    let plain_free = || without.and_then(|(_, plain)| free_plain.get_or_init(|| breaking::breaks(plain, first, width, prev, penalty, None)).as_ref());
    // Breaks of `count` lines weighed with the white before a sign alone: their cost above the
    // cheapest breaks, both so, on top of the cheapest breaks with every rule; drawn only where
    // that cost on one page is below `bound`. Each line keeps every rule where it has room for
    // them.
    let plain_try = |count: usize, bound: f32| -> Option<Weighed<'a>> {
        let (_, plain) = without?;
        let free_plain = plain_free()?;
        let alt = breaking::breaks(plain, first, width, prev, penalty, Some(count))?;
        let cost = free.cost + (alt.cost - free_plain.cost).max(0.0);
        if cost + PAGE_COST >= bound {
            return None;
        }
        let lines: Vec<(breaking::Line, bool)> = alt
            .lines
            .iter()
            .map(|l| {
                let target = if l.first == 0 { first } else { width };
                let (kept, _) = breaking::fit_line(items, l.first, l.last, target);
                if kept.ragged || kept.force >= breaking::TIGHT_FORCE {
                    (kept, false)
                } else {
                    (*l, true)
                }
            })
            .collect();
        Some(weigh(cost, draw(&lines)))
    };
    // With every rule: one or two lines fewer.
    for fewer in 1..=FEWER_LINES.min(free.lines.len() - 1) {
        let count = free.lines.len() - fewer;
        if !could_save(count) {
            continue;
        }
        let Some(alt) = breaking::breaks(items, first, width, prev, penalty, Some(count)) else { break };
        // Drawn only where its lines could pay for themselves on one page: below the cheapest
        // lines with what their pages cost for how they are set. Every breaking drawn is weighed
        // ([`keep`]).
        if alt.cost + PAGE_COST < rules[0].weighed() {
            rules.push(weigh(alt.cost, draw(&keeping(&alt.lines))));
        }
    }
    let kept = keep(&rules);
    // With the white before a sign alone, only where that takes fewer pages than the breaks
    // kept with every rule, for less than the least total with them: the same counts, and where
    // the rules widen the bars so much that the cheapest breaks so have fewer lines still,
    // those breaks and one or two lines fewer.
    let Some(fp) = plain_free() else { return rules.swap_remove(kept).blocks };
    let mut counts: Vec<usize> = (1..=FEWER_LINES).filter_map(|f| free.lines.len().checked_sub(f)).collect();
    counts.extend((0..=FEWER_LINES).filter_map(|f| fp.lines.len().checked_sub(f)).filter(|&c| c < free.lines.len()));
    counts.retain(|&c| c > 0);
    counts.sort_unstable_by(|a, b| b.cmp(a));
    counts.dedup();
    let (least, rules_pages) = (rules.iter().map(Weighed::total).fold(f32::INFINITY, f32::min), rules[kept].pages);
    let mut saving: Vec<Weighed<'a>> = Vec::new();
    for count in counts {
        if !could_save(count) {
            continue;
        }
        // Drawn only where it could be kept: on one page below the least total with every rule
        // and below the weighed total of the breaks kept so far.
        let bound = if saving.is_empty() { least } else { least.min(saving[keep(&saving)].weighed()) };
        if let Some(w) = plain_try(count, bound).filter(|w| w.total() < least && w.pages < rules_pages) {
            saving.push(w);
        }
    }
    if saving.is_empty() {
        rules.swap_remove(kept).blocks
    } else {
        let k = keep(&saving);
        saving.swap_remove(k).blocks
    }
}

/// One [`Element`] per event: the drawn ones (chords, rests, whole-bar rests) first, in
/// measure, voice and event order, then the spacers (their marks have addresses too); the
/// table of drawn ones and the table of all.
fn element_table(piece: &Piece, n: usize) -> (Vec<Element>, ElementTable, EventTable) {
    let mut elements = Vec::new();
    let mut table = Vec::with_capacity(n);
    let element = |e: &ir::Event| Element {
        id: e.src.id(),
        stream: e.src.stream.clone(),
        label: e.src.label,
        index: e.src.index,
        onset: (!matches!(e.kind, ir::EventKind::MeasureRest)).then_some(e.onset),
    };
    for m in &piece.measures[..n] {
        let mut per_voice = Vec::with_capacity(m.voices.len());
        for vm in &m.voices {
            let mut per_event = Vec::with_capacity(vm.events.len());
            for e in &vm.events {
                if matches!(e.kind, ir::EventKind::Spacer) {
                    per_event.push(None);
                    continue;
                }
                per_event.push(Some(elements.len() as u32));
                elements.push(element(e));
            }
            per_voice.push(per_event);
        }
        table.push(per_voice);
    }
    let mut all: EventTable = Vec::with_capacity(n);
    for (m, drawn) in piece.measures[..n].iter().zip(&table) {
        let mut per_voice = Vec::with_capacity(m.voices.len());
        for (vm, drawn) in m.voices.iter().zip(drawn) {
            let mut per_event = Vec::with_capacity(vm.events.len());
            for (e, d) in vm.events.iter().zip(drawn) {
                per_event.push(d.unwrap_or_else(|| {
                    elements.push(element(e));
                    elements.len() as u32 - 1
                }));
            }
            per_voice.push(per_event);
        }
        all.push(per_voice);
    }
    (elements, table, all)
}

/// Height of a curve over a `width`: it rises by `slope` per sp at first, and each further sp
/// adds less in proportion to the room left under `limit`, which it approaches and never
/// passes: `limit * (1 - exp(-slope * width / limit))`.
pub(crate) fn levelling_height(width: f32, slope: f32, limit: f32) -> f32 {
    limit * (1.0 - (-(width.max(0.0) * slope / limit)).exp())
}

/// Staff y (sp, 0 on the top line, down) of a staff position (steps, 0 on the middle line,
/// up).
pub fn staff_y(pos: f32) -> f32 {
    2.0 - pos * 0.5
}

/// The value of an exact time as a float (whole notes). [`Frac`] has no accessors, so this
/// reads its `Debug` form (`Frac { n: 3, d: 8 }`) and falls back to bisection by comparison.
pub fn frac_f64(x: Frac) -> f64 {
    let s = format!("{x:?}");
    let field = |key: &str| -> Option<i128> {
        let i = s.find(key)? + key.len();
        let rest = &s[i..];
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-')).unwrap_or(rest.len());
        rest[..end].parse::<i128>().ok()
    };
    match (field("n: "), field("d: ")) {
        (Some(n), Some(d)) if d != 0 => n as f64 / d as f64,
        _ => bisect(x),
    }
}

fn bisect(x: Frac) -> f64 {
    const SCALE: i128 = 1 << 40;
    let (mut lo, mut hi) = (-(1i128 << 50), 1i128 << 50);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        match Frac::new(mid, SCALE) {
            Some(f) if f <= x => lo = mid,
            _ => hi = mid,
        }
    }
    lo as f64 / SCALE as f64
}

/// `a + b`, keeping `a` on overflow (no written duration gets near it).
pub(crate) fn fadd(a: Frac, b: Frac) -> Frac {
    a.checked_add(b).unwrap_or(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frac_values() {
        assert_eq!(frac_f64(Frac::new(3, 8).unwrap()), 0.375);
        assert_eq!(frac_f64(Frac::new(-1, 3).unwrap()), -1.0 / 3.0);
        assert_eq!(frac_f64(Frac::int(2)), 2.0);
        assert!((bisect(Frac::new(1, 3).unwrap()) - 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn a4_metrics() {
        let p = PageMetrics::from_setup(&PageSetup::default(), 1.75);
        assert!((p.width - 120.0).abs() < 1e-4);
        assert!((p.line_width() - 102.857).abs() < 1e-2);
    }
}
