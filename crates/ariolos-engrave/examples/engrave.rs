//! Command line engraver:
//!
//! ```text
//! engrave <in.ly> [--dump <tsv>] [--svg <svg>] [--pdf <pdf>] [--png <png>] [--endless] [--page N]
//!         [--font bravura|emmentaler] [--svg-text outlines|font]
//!         [--paper a4|a3|a2|b4|letter|legal|tabloid] [--landscape] [--fit] [--staff-space-mm <mm>] [--hide-empty off|after_first|all]
//!         [--combine] [--pair <stream1>,<stream2>[,<name>[,<short>]]]... [--combine-skip <a>,<b>]...
//! ```
//!
//! Every output is optional. The dump and the PDF hold the whole piece. SVG and PNG are one
//! file per page: page 1 at the given path, page k as `<name>-k.<ext>`; with `--page N` only
//! page N, at the given path. PNGs are the SVG rendered by resvg at 12 px per staff space,
//! with text as glyph outlines (resvg is built without fonts). SVG files are standalone, with
//! text as outlines too unless `--svg-text font` asks for real `<text>` (which needs the font
//! installed or served). `--font` chooses the music font (Emmentaler,
//! [`ariolos_engrave::DEFAULT_FONT`], by default).
//!
//! The other options are the display setting ([`ariolos_engrave::app::Display`], which
//! `ariolos score engrave --display` takes as JSON), engraved as `app::reply` engraves it:
//! - `--paper`: the paper of the pages, A4 by default; `--landscape` turns it on its long side.
//! - `--staff-space-mm`: millimetres per staff space, 1.75 by default, 1 to 3
//!   ([`ariolos_engrave::app::STAFF_SPACE_MM`]); with `--fit` the largest size.
//! - `--fit`: the largest staff size up to the set one at which the score fits the paper, never
//!   below 1.23 mm ([`ariolos_engrave::layout::fit`]); the size found goes to stderr (`fit:`).
//!   Below the floor the score is squeezed as at a fixed size (`layout.overfull`, `layout.fit`).
//! - `--hide-empty`: leave out the staves that rest through a system; `after_first` keeps the
//!   piece's first system whole ([`ariolos_engrave::layout::visibility`]).
//! - `--combine` puts player pairs of the same instrument on one staff, found by name (Flute 1
//!   and 2, Horns 3 and 4: [`ariolos_engrave::combine`]); `--pair` names a pair by stream
//!   (bar-variable prefix) and combines just that pair unless `--combine` is given too;
//!   `--combine-skip` leaves a found pair on its two staves. The pairs applied and the pairs
//!   refused (`combine.*`) go to stderr.
//!
//! The endless strip has no paper: `--endless` refuses `--paper`, `--landscape` and `--fit`, and takes the
//! staff size, the hiding (the strip is one system, the first) and the pairs. Bars wider than
//! their line are warned (`layout.overfull_width`), and pages that do not fit their paper get the
//! larger-paper advice after the layout's warnings (`layout.fit_holds`: `--fit` holds the
//! score; `layout.larger_paper`: a larger `--paper` does, or none).
//!
//! Front-end and layout warnings, and characters the text font lacks, go to stderr; a refusal
//! exits with status 2, bad arguments with 1.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use ariolos_engrave::app::{self, Display};
use ariolos_engrave::combine::{self, PairSpec, Spec};
use ariolos_engrave::font::{Font, MusicFont};
use ariolos_engrave::layout::fit::FitOutcome;
use ariolos_engrave::layout::paper::Paper;
use ariolos_engrave::layout::visibility::HideEmpty;
use ariolos_engrave::scene::{Engraving, Shape};
use ariolos_engrave::svg::{page_svg, SvgOptions, TextMode};
use ariolos_engrave::{dump, front, layout, notation, pdf, text, Error};

const PX_PER_SP: f32 = 12.0;

const USAGE: &str = "usage: engrave <in.ly> [--dump F] [--svg F] [--pdf F] [--png F] [--endless] [--page N] \
[--font bravura|emmentaler] [--svg-text outlines|font] [--paper a4|a3|a2|b4|letter|legal|tabloid] [--landscape] [--fit] [--staff-space-mm MM] \
[--hide-empty off|after_first|all] [--combine] [--pair A,B[,NAME[,SHORT]]]... [--combine-skip A,B]...";

struct Args {
    input: PathBuf,
    dump: Option<PathBuf>,
    svg: Option<PathBuf>,
    pdf: Option<PathBuf>,
    png: Option<PathBuf>,
    page: Option<usize>,
    timing: bool,
    font: MusicFont,
    svg_text: TextMode,
    /// The view, paper, staff size, fit, hiding and player pairs (`combine: None` combines
    /// nothing).
    display: Display,
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        input: PathBuf::new(),
        dump: None,
        svg: None,
        pdf: None,
        png: None,
        page: None,
        timing: false,
        font: ariolos_engrave::DEFAULT_FONT,
        svg_text: TextMode::Outlines,
        display: Display::default(),
    };
    let mut input = None;
    let mut paper = false;
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--dump" => a.dump = Some(value("--dump")?.into()),
            "--svg" => a.svg = Some(value("--svg")?.into()),
            "--pdf" => a.pdf = Some(value("--pdf")?.into()),
            "--png" => a.png = Some(value("--png")?.into()),
            "--page" => {
                let v = value("--page")?;
                let n: usize = v.parse().map_err(|_| format!("--page wants a number, not {v}"))?;
                if n == 0 {
                    return Err("pages count from 1".into());
                }
                a.page = Some(n);
            }
            "--font" => {
                let v = value("--font")?;
                a.font = MusicFont::from_name(&v).ok_or_else(|| format!("--font wants bravura or emmentaler, not {v}"))?;
            }
            "--svg-text" => {
                a.svg_text = match value("--svg-text")?.as_str() {
                    "outlines" => TextMode::Outlines,
                    "font" => TextMode::Font,
                    v => return Err(format!("--svg-text wants outlines or font, not {v}")),
                }
            }
            "--endless" => a.display.endless = true,
            "--paper" => {
                let v = value("--paper")?;
                a.display.paper =
                    Paper::from_name(&v.to_ascii_lowercase()).ok_or_else(|| format!("--paper wants a4, a3, a2, b4, letter, legal or tabloid, not {v}"))?;
                paper = true;
            }
            "--landscape" => {
                a.display.landscape = true;
                paper = true;
            }
            "--fit" => a.display.fit = true,
            "--staff-space-mm" => {
                let v = value("--staff-space-mm")?;
                let range = app::STAFF_SPACE_MM;
                a.display.staff_space_mm = v.parse::<f32>().ok().filter(|mm| range.contains(mm)).ok_or_else(|| {
                    format!("--staff-space-mm wants {} to {} (millimetres per staff space), not {v}", range.start(), range.end())
                })?;
            }
            "--hide-empty" => {
                let v = value("--hide-empty")?;
                a.display.hide_empty =
                    HideEmpty::from_name(&v).ok_or_else(|| format!("--hide-empty wants off, after_first or all, not {v}"))?;
            }
            "--combine" => a.display.combine.get_or_insert_with(Spec::default).auto = true,
            "--pair" => {
                let v = value("--pair")?;
                let mut parts = v.split(',').map(str::trim);
                let (Some(one), Some(two)) = (parts.next().filter(|s| !s.is_empty()), parts.next().filter(|s| !s.is_empty())) else {
                    return Err(format!("--pair wants <stream1>,<stream2>[,<name>[,<short>]], not {v}"));
                };
                let (name, short) = (parts.next().map(str::to_owned), parts.next().map(str::to_owned));
                if parts.next().is_some() {
                    return Err(format!("--pair wants at most four fields, not {v}"));
                }
                let pair = PairSpec { streams: [one.to_owned(), two.to_owned()], name, short };
                a.display.combine.get_or_insert_with(Spec::default).pairs.push(pair);
            }
            "--combine-skip" => {
                let v = value("--combine-skip")?;
                let Some((one, two)) = v.split_once(',').filter(|(x, y)| !x.trim().is_empty() && !y.trim().is_empty() && !y.contains(','))
                else {
                    return Err(format!("--combine-skip wants <stream1>,<stream2>, not {v}"));
                };
                a.display.combine.get_or_insert_with(Spec::default).skip.push([one.trim().to_owned(), two.trim().to_owned()]);
            }
            "--time" => a.timing = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => {
                if input.replace(PathBuf::from(s)).is_some() {
                    return Err("give one input file".into());
                }
            }
        }
    }
    a.input = input.ok_or(USAGE)?;
    if a.display.endless && (paper || a.display.fit) {
        return Err("--endless is one strip without paper: leave out --paper, --landscape and --fit".into());
    }
    Ok(a)
}

/// `out.svg` for page 1, `out-2.svg` for page 2.
fn page_path(base: &Path, page: usize, single: bool) -> PathBuf {
    if single || page == 1 {
        return base.to_path_buf();
    }
    let stem = base.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = match base.extension() {
        Some(ext) => format!("{stem}-{page}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{page}"),
    };
    base.with_file_name(name)
}

fn render_png(eng: &Engraving, page: usize, font: &Font, path: &Path) -> Result<(), String> {
    let svg = page_svg(eng, page, font, &SvgOptions { standalone: false, ids: false, text: TextMode::Outlines });
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).map_err(|e| e.to_string())?;
    let size = tree.size();
    let (w, h) = ((size.width() * PX_PER_SP).ceil() as u32, (size.height() * PX_PER_SP).ceil() as u32);
    let mut pix = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("page too large for a picture")?;
    pix.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(PX_PER_SP, PX_PER_SP), &mut pix.as_mut());
    pix.save_png(path).map_err(|e| e.to_string())
}

/// One line per text item with characters the text font lacks (they print as gaps).
fn missing_characters(eng: &Engraving) -> Vec<String> {
    let items = eng.pages.iter().flat_map(|p| p.items.iter().chain(p.systems.iter().flat_map(|s| s.items.iter())));
    items
        .filter_map(|it| match &it.shape {
            Shape::Text { text: t, style, .. } => {
                let m = text::missing(t, *style);
                (!m.is_empty()).then(|| {
                    let codes: Vec<String> = m.iter().map(|c| format!("U+{:04X}", *c as u32)).collect();
                    format!("the text font has no glyph for {} in {t:?} (left blank)", codes.join(", "))
                })
            }
            _ => None,
        })
        .collect()
}

/// An engraving and what the display setting applied beside it.
struct Engraved {
    eng: Engraving,
    /// The front end's warnings, the spans nothing ends and the pairs refused (`combine.*`);
    /// the layout's own follow ([`Engraving::warnings`]).
    warnings: Vec<Error>,
    /// The larger-paper advice ([`app::advice_warning`]), after the layout's warnings.
    advice: Option<Error>,
    /// The fit's outcome, with `--fit` on pages.
    fit: Option<FitOutcome>,
}

/// Engraves `src` with a display setting as `app::reply` does, with the front end's own
/// refusal messages: spans nothing ends are read from the source itself, player pairs are
/// combined once before the notation (the pairs applied go to stderr, the refusals follow the
/// front end's warnings), then the layout with the fit, and for pages that do not fit the advice
/// on the setting's paper.
fn engrave(src: &str, d: &Display, choice: MusicFont) -> Result<Engraved, Error> {
    let (piece, mut warnings) = front::build(src)?;
    warnings.extend(layout::unterminated(&piece));
    let piece = match &d.combine {
        Some(spec) => {
            let combined = combine::apply(&piece, spec);
            warnings.extend(combined.warnings);
            for p in &combined.pairs {
                let name = p.name.as_deref().unwrap_or("");
                eprintln!("combined: {} + {} on staff {} ({name})", p.streams[0], p.streams[1], p.staves[0]);
            }
            combined.piece
        }
        None => piece,
    };
    let notated = notation::notate(&piece);
    let paper = (!d.endless).then_some(d.paper);
    let outcome = layout::layout_outcome(&piece, &notated, choice.font(), &d.options(), paper);
    let advice = outcome.advice.zip(paper).map(|(a, p)| app::advice_warning(a, p));
    Ok(Engraved { eng: outcome.engraving, warnings, advice, fit: outcome.fit })
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

fn run(a: &Args) -> Result<(), (u8, String)> {
    let src = std::fs::read_to_string(&a.input).map_err(|e| (1, format!("{}: {e}", a.input.display())))?;
    let t = Instant::now();
    let Engraved { eng, warnings, advice, fit } = engrave(&src, &a.display, a.font).map_err(|e| (2, e.to_string()))?;
    if a.timing {
        eprintln!("engrave: {:?}", t.elapsed());
    }
    if let Some(f) = fit {
        let verdict = if f.fits { "fits" } else { "does not fit" };
        let paper = a.display.paper.label();
        let plural = if f.engravings == 1 { "" } else { "s" };
        eprintln!("fit: {:.2} mm per staff space, {verdict} {paper} ({} engraving{plural})", f.staff_space_mm, f.engravings);
    }
    for w in warnings.iter().chain(&eng.warnings).chain(&advice) {
        eprintln!("warning: {w}");
    }
    for m in missing_characters(&eng) {
        eprintln!("warning: {m}");
    }
    let f = a.font.font();
    let io = |e: String| (1u8, e);
    if let Some(p) = &a.dump {
        write(p, dump::dump(&eng, f).as_bytes()).map_err(io)?;
    }
    if let Some(p) = &a.pdf {
        write(p, &pdf::to_pdf(&eng, f)).map_err(io)?;
    }
    let pages: Vec<usize> = match a.page {
        Some(n) if n <= eng.pages.len() => vec![n],
        Some(n) => return Err((1, format!("the engraving has {} pages, not {n}", eng.pages.len()))),
        None => (1..=eng.pages.len()).collect(),
    };
    let single = a.page.is_some();
    if let Some(p) = &a.svg {
        for &k in &pages {
            let svg = page_svg(&eng, k - 1, f, &SvgOptions { standalone: true, ids: true, text: a.svg_text });
            write(&page_path(p, k, single), svg.as_bytes()).map_err(io)?;
        }
    }
    if let Some(p) = &a.png {
        for &k in &pages {
            render_png(&eng, k - 1, f, &page_path(p, k, single)).map_err(io)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, msg)) => {
            eprintln!("{msg}");
            ExitCode::from(code)
        }
    }
}
