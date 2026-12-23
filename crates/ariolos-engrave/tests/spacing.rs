//! Spacing, line breaking and page breaking on whole pieces: geometry asserted on the scene
//! (head positions, staff line ends, system origins), so the spacing rules are protected by
//! code and not only by eye.

use std::collections::HashMap;
use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::layout::{self, breaking, spacing, Options, PageMetrics, PageSetup};
use ariolos_engrave::scene::{Engraving, Role, Shape};
use ariolos_engrave::{engrave, front, notation};

/// The font [`engrave`] lays out with ([`ariolos_engrave::DEFAULT_FONT`], Emmentaler).
fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixture(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1").join(format!("{name}.ly"));
    std::fs::read_to_string(p).unwrap()
}

fn fixture_names() -> Vec<String> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1");
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

const HEAD: &str = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { title = \"T\" tagline = ##f }\n";

/// A one-staff piece from bar bodies (bars `m.1`, `m.2`, ...).
fn piece(bars: &[&str], time: &str) -> String {
    let mut s = String::from(HEAD);
    for (i, b) in bars.iter().enumerate() {
        s.push_str(&format!("m.{} = {{ {b} }}\n", i + 1));
    }
    let refs: Vec<String> = (1..=bars.len()).map(|i| format!("\\m.{i}")).collect();
    s.push_str(&format!(
        "m = {{ \\clef treble \\key c \\major \\time {time} {} | \\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} \\midi {{}} }}\n",
        refs.join(" | ")
    ));
    s
}

/// A piano piece of one bar per staff.
fn piano(upper: &str, lower: &str) -> String {
    format!(
        "{HEAD}upper.1 = {{ {upper} }}\nlower.1 = {{ {lower} }}\n\
         upper = {{ \\clef treble \\key c \\major \\time 4/4 \\upper.1 | \\bar \"|.\" }}\n\
         lower = {{ \\clef bass \\key c \\major \\time 4/4 \\lower.1 | \\bar \"|.\" }}\n\
         \\score {{ \\new PianoStaff << \\new Staff \\upper \\new Staff \\lower >> \\layout {{}} \\midi {{}} }}\n"
    )
}

fn engrave_ok(src: &str, opts: &Options) -> Engraving {
    engrave(src, opts).unwrap_or_else(|e| panic!("refused: {e}")).0
}

/// Left edge of every note event's leftmost head, by element id: (system number, page x).
fn heads(eng: &Engraving) -> HashMap<String, (usize, f32)> {
    let f = font();
    let mut out: HashMap<String, (usize, f32)> = HashMap::new();
    let mut sys_no = 0;
    for p in &eng.pages {
        for s in &p.systems {
            for it in s.items.iter().filter(|i| i.role == Role::NoteHead) {
                let Some(e) = it.element else { continue };
                let x = item_bounds(&it.shape, f).x0 + s.origin.0;
                let id = eng.elements[e as usize].id.clone();
                let v = out.entry(id).or_insert((sys_no, x));
                v.1 = v.1.min(x);
            }
            sys_no += 1;
        }
    }
    out
}

/// Head-to-head distances along bar `<stream>.<bar>` (events 0..n).
fn gaps(eng: &Engraving, stream: &str, bar: u32, events: usize) -> Vec<f32> {
    let h = heads(eng);
    (1..events)
        .map(|k| h[&format!("{stream}.{bar}:{k}")].1 - h[&format!("{stream}.{bar}:{}", k - 1)].1)
        .collect()
}

/// Right end of the staff lines per system, page x.
fn line_ends(eng: &Engraving) -> Vec<f32> {
    eng.pages
        .iter()
        .flat_map(|p| p.systems.iter())
        .map(|s| {
            s.items
                .iter()
                .filter(|i| i.role == Role::StaffLine)
                .map(|i| match i.shape {
                    Shape::Line { x1, .. } => x1 + s.origin.0,
                    _ => 0.0,
                })
                .fold(0.0f32, f32::max)
        })
        .collect()
}

fn right_margin() -> f32 {
    let pm = PageMetrics::from_setup(&PageSetup::default(), 1.75);
    pm.width - pm.right
}

/// The line breaks of a piece as `layout` computes them before it looks at pages
/// ([`layout::line_breaks`]).
fn lines_of(src: &str) -> Vec<breaking::Line> {
    let f = font();
    let (piece, _) = front::build(src).unwrap();
    let notated = notation::notate(&piece);
    let lines = layout::line_breaks(&piece, &notated, f, &Options::default());
    if std::env::var_os("SPACING_REPORT").is_some() {
        for l in &lines {
            eprintln!("line {}..={} force {:.3} width {:.1} ragged {}", l.first, l.last, l.force, l.width, l.ragged);
        }
    }
    lines
}

/// Prints the line breaks of a fixture:
/// `SPACING_REPORT=1 FIXTURE=name cargo test --test spacing report -- --ignored --nocapture`.
#[test]
#[ignore = "development aid: prints the line breaks of a fixture"]
fn report() {
    let name = std::env::var("FIXTURE").unwrap_or_else(|_| "long-melody".into());
    lines_of(&fixture(&name));
}

// ------------------------------------------------------------------------------------------
// Horizontal spacing
// ------------------------------------------------------------------------------------------

#[test]
fn endless_view_spaces_by_the_duration_table() {
    // Middle-line notes, all stems down: no optical correction.
    let eng = engrave_ok(&piece(&["b'8 b'8 b'4 b'2", "b'16 b'16 b'16 b'16 b'4 b'2"], "4/4"), &Options::endless());
    let g = gaps(&eng, "m", 1, 4);
    let want = [spacing::duration_space(0.125), spacing::duration_space(0.125), spacing::duration_space(0.25)];
    for (got, want) in g.iter().zip(want) {
        assert!((got - want).abs() < 1e-3, "{g:?}");
    }
    let g = gaps(&eng, "m", 2, 6);
    for &x in &g[..3] {
        assert!((x - spacing::duration_space(1.0 / 16.0)).abs() < 1e-3, "{g:?}");
    }
    // Sixteenths keep 0.8 sp of white between black heads (LilyPond 0.6 among eighths).
    let head = font().bbox(ariolos_engrave::smufl::NOTEHEAD_BLACK).unwrap().x1;
    assert!(g[0] - head > 0.75, "{g:?}");
    // Long notes keep a little room: a half note's gap is at least 1.3 quarter gaps
    // (LilyPond 1.32 in music of eighths).
    assert!(spacing::duration_space(0.5) / spacing::duration_space(0.25) >= 1.3);
}

#[test]
fn opposite_stems_get_optical_corrections() {
    // e' (stem up) to c'' (stem down) and back: the stems share about half a stem length.
    let eng = engrave_ok(&piece(&["e'4 c''4 e'4 c''4", "e'4 f'4 g'4 a'4"], "4/4"), &Options::endless());
    let q = spacing::duration_space(0.25);
    let g = gaps(&eng, "m", 1, 4);
    let (up_down, down_up) = (g[0] - q, q - g[1]);
    // At most the stems' weight times a head's width.
    let most = spacing::STEM_WEIGHT * font().bbox(ariolos_engrave::smufl::NOTEHEAD_BLACK).unwrap().x1;
    assert!(up_down > 0.1 && up_down <= most + 1e-3, "{g:?}");
    assert!(down_up > 0.1 && down_up <= most + 1e-3, "{g:?}");
    assert!((g[0] - g[2]).abs() < 1e-3, "{g:?}");
    // Same direction: no correction.
    for x in gaps(&eng, "m", 2, 4) {
        assert!((x - q).abs() < 1e-3);
    }
    // Inside one beam the stems share a direction and the gaps stay equal.
    let eng = engrave_ok(&piece(&["e'8 c''8 e'8 c''8 e'8 c''8 e'8 c''8"], "4/4"), &Options::endless());
    let g = gaps(&eng, "m", 1, 4);
    assert!(g.iter().all(|x| (x - g[0]).abs() < 1e-3), "{g:?}");
}

#[test]
fn accidentals_in_a_run_share_their_room() {
    // A chromatic run inside the staff (no ledger lines): most gaps hold an accidental; the
    // run is evened out.
    let run = "f'16 fs'16 g'16 gs'16 a'16 as'16 b'16 c''16 cs''16 d''16 ds''16 e''16 f''16 fs''16 g''16 gs''16";
    let eng = engrave_ok(&piece(&[run], "4/4"), &Options::endless());
    let g = gaps(&eng, "m", 1, 16);
    let (lo, hi) = g.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(hi - lo < 0.12, "uneven run: {g:?}");
    assert!(lo > spacing::duration_space(1.0 / 16.0), "{g:?}");
    assert!(ariolos_engrave::checks::check(&eng, font()).is_empty());
    // A lone accidental keeps its own wider gap; the others stay at the table.
    let eng = engrave_ok(
        &piece(&["b'16 c''16 d''16 e''16 fs''16 g''16 e''16 d''16 c''16 b'16 c''16 d''16 e''16 d''16 c''16 b'16"], "4/4"),
        &Options::endless(),
    );
    let g = gaps(&eng, "m", 1, 16);
    let s16 = spacing::duration_space(1.0 / 16.0);
    assert!(g[3] > s16 + 0.2, "{g:?}");
    for (k, x) in g.iter().enumerate().filter(|&(k, _)| k != 3) {
        assert!((x - s16).abs() < 1e-3, "gap {k}: {g:?}");
    }
}

#[test]
fn a_rod_over_several_columns_spreads_over_them() {
    // The upper staff jumps from c'' to a chord of five sharps over two thirty-second
    // gaps of the lower staff: both gaps widen alike instead of the second alone.
    let src = piano("c''16 <cs' es' gs' bs' ds''>16 r8 r4 r2", "c32 d32 e32 f32 g8 r4 r2");
    let eng = engrave_ok(&src, &Options::endless());
    let g = gaps(&eng, "lower", 1, 4);
    let s32 = spacing::duration_space(1.0 / 32.0);
    assert!(g[0] + g[1] > 2.0 * s32 + 0.3, "the rod binds: {g:?}");
    assert!((g[0] - g[1]).abs() < 0.05, "{g:?}");
    assert!(ariolos_engrave::checks::check(&eng, font()).is_empty());
}

#[test]
fn hairpins_get_room_between_their_dynamics() {
    // ff > p over two half notes inside a bar, and mf > pp from a half note over the bar line:
    // the notes' centres stand at least HAIRPIN_ROOM plus half of each dynamic apart (LilyPond
    // squeezes such a hairpin to almost nothing).
    let eng = engrave_ok(&piece(&["g''2\\ff\\> e''2\\p", "b'2 g'2\\mf\\>", "a'1\\pp"], "4/4"), &Options::endless());
    let h = heads(&eng);
    let f = font();
    let half = |code: u32| f.bbox(code).map_or(0.0, |b| (b.x1 - b.x0) / 2.0);
    let centre = |id: &str, w: f32| h[id].1 + w / 2.0;
    let half_head = f.bbox(ariolos_engrave::smufl::NOTEHEAD_HALF).unwrap().x1;
    let whole_head = f.bbox(ariolos_engrave::smufl::NOTEHEAD_WHOLE).unwrap().x1;
    use ariolos_engrave::smufl::{DYNAMIC_FF, DYNAMIC_MF, DYNAMIC_PIANO, DYNAMIC_PP};
    let inside = centre("m.1:1", half_head) - centre("m.1:0", half_head);
    assert!(inside >= half(DYNAMIC_FF) + spacing::HAIRPIN_ROOM + half(DYNAMIC_PIANO) - 1e-3, "{inside}");
    let across = centre("m.3:0", whole_head) - centre("m.2:1", half_head);
    assert!(across >= half(DYNAMIC_MF) + spacing::HAIRPIN_ROOM + half(DYNAMIC_PP) - 0.05, "{across}");
    assert!(ariolos_engrave::checks::check(&eng, f).is_empty());
}

#[test]
fn endless_view_is_one_line_at_natural_width() {
    let bars: Vec<&str> = (0..30).map(|_| "b'4 b'4 b'4 b'4").collect();
    let eng = engrave_ok(&piece(&bars, "4/4"), &Options::endless());
    assert_eq!(eng.pages.len(), 1);
    assert_eq!(eng.pages[0].systems.len(), 1);
    let q = spacing::duration_space(0.25);
    for bar in [1, 15, 30] {
        for x in gaps(&eng, "m", bar, 4) {
            assert!((x - q).abs() < 1e-3);
        }
    }
}

// ------------------------------------------------------------------------------------------
// Line breaking
// ------------------------------------------------------------------------------------------

#[test]
fn lines_are_rarely_compressed_much() {
    // Over every fixture: no line of several measures is squeezed by much more than
    // breaking::TIGHT_FORCE (LilyPond squeezes its lines up to a fifth of their width), and
    // the typical line is near its natural width (LilyPond's median fill 0.99).
    let mut forces = Vec::new();
    for name in fixture_names() {
        let src = fixture(&name);
        if front::build(&src).is_err() {
            continue;
        }
        for l in lines_of(&src) {
            if l.ragged {
                continue;
            }
            if l.last > l.first {
                assert!(l.force > breaking::TIGHT_FORCE - 0.1, "{name}: line {}..={} force {}", l.first, l.last, l.force);
            }
            forces.push(l.force);
        }
    }
    forces.sort_by(f32::total_cmp);
    let median = forces[forces.len() / 2];
    assert!((-0.1..=0.3).contains(&median), "median force {median}");
}

#[test]
fn no_crammed_line_before_a_short_last_line() {
    // The first line must not squeeze in five chord measures and leave two.
    let lines = lines_of(&fixture("chord-accidental-stack"));
    assert!(lines.iter().all(|l| l.force >= 0.0), "{lines:?}");
    let counts: Vec<usize> = lines.iter().map(|l| l.last - l.first + 1).collect();
    assert!(counts.iter().max().unwrap() - counts.iter().min().unwrap() <= 1, "{counts:?}");
}

#[test]
fn a_one_line_piece_is_justified_from_seventy_percent() {
    let bar = "c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8";
    // Three bars of eighths fill about 75 % of the first line: justified to the margin.
    let eng = engrave_ok(&piece(&[bar, bar, bar], "4/4"), &Options::default());
    let ends = line_ends(&eng);
    assert_eq!(ends.len(), 1);
    assert!((ends[0] - right_margin()).abs() < 0.05, "{ends:?}");
    // Two bars fill about half: natural width.
    let eng = engrave_ok(&piece(&[bar, bar], "4/4"), &Options::default());
    let ends = line_ends(&eng);
    assert!(ends[0] < right_margin() - 20.0, "{ends:?}");
}

#[test]
fn equal_measures_get_equal_space_on_every_line() {
    let bars: Vec<&str> = (0..41).map(|_| "b'4 c''4 b'4 c''4").collect();
    let eng = engrave_ok(&piece(&bars, "4/4"), &Options::default());
    let h = heads(&eng);
    // Quarter gap per system (from each bar's first two notes).
    let mut per_system: HashMap<usize, Vec<f32>> = HashMap::new();
    for bar in 1..=41 {
        let (s, a) = h[&format!("m.{bar}:0")];
        let (_, b) = h[&format!("m.{bar}:1")];
        per_system.entry(s).or_default().push(b - a);
    }
    let systems = per_system.len();
    let mut justified = Vec::new();
    for (s, v) in &per_system {
        assert!(v.iter().all(|x| (x - v[0]).abs() < 1e-3), "system {s}: {v:?}");
        if *s + 1 < systems {
            justified.push(v[0]);
        }
    }
    let (lo, hi) = justified.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    // Squeezed at most a little, as LilyPond's lines are.
    assert!(lo >= 0.93 * spacing::duration_space(0.25), "a line is squeezed: {justified:?}");
    assert!(hi / lo < 1.1, "{justified:?}");
}

// ------------------------------------------------------------------------------------------
// Pages
// ------------------------------------------------------------------------------------------

/// Systems per page: (top line y of the system, bottom line y of its last staff).
fn page_systems(eng: &Engraving) -> Vec<Vec<(f32, f32)>> {
    eng.pages
        .iter()
        .map(|p| {
            p.systems
                .iter()
                .map(|s| (s.origin.1, s.origin.1 + s.staff_tops.last().copied().unwrap_or(0.0) + 4.0))
                .collect()
        })
        .collect()
}

#[test]
fn pages_are_full_even_and_without_widows() {
    let bars: Vec<&str> = (0..150).map(|_| "b'4 c''4 b'4 c''4").collect();
    let eng = engrave_ok(&piece(&bars, "4/4"), &Options::default());
    let pages = page_systems(&eng);
    assert!(pages.len() >= 2, "{} pages", pages.len());
    let pm = PageMetrics::from_setup(&PageSetup::default(), 1.75);
    let bottom = pm.height - pm.bottom;
    // Distances between systems, after a page's first system (the piece's first system has
    // no bar number, so its distance to the next may differ).
    let pitch = |p: &Vec<(f32, f32)>| -> Vec<f32> { p.windows(2).skip(1).map(|w| w[1].0 - w[0].0).collect() };
    for (k, p) in pages.iter().enumerate() {
        let d = pitch(p);
        assert!(d.iter().all(|x| (x - d[0]).abs() < 0.01), "page {k}: uneven {d:?}");
        if k + 1 < pages.len() {
            // Full: no room left for another system at the plain distance.
            let last_bottom = p.last().unwrap().1;
            assert!(bottom - last_bottom < 13.0, "page {k} ends at {last_bottom}, bottom {bottom}");
        }
    }
    // The last page holds more than a widow's share and keeps the spacing of the page before.
    let last = pages.last().unwrap();
    assert!(last.len() >= 3, "last page: {} systems", last.len());
    let (a, b) = (pitch(&pages[pages.len() - 2]), pitch(last));
    if let (Some(a), Some(b)) = (a.first(), b.first()) {
        assert!((a - b).abs() < 0.01, "{a} vs {b}");
    }
}

#[test]
fn long_melody_breaks_into_comfortable_lines_and_pages() {
    let eng = engrave_ok(&fixture("long-melody"), &Options::default());
    let systems: Vec<_> = eng.pages.iter().flat_map(|p| p.systems.iter()).collect();
    // Five to nine measures a line, as LilyPond's 5 to 8 (a ragged last line may hold fewer),
    // every line near its natural width: squeezed or stretched by at most a fifth of its
    // white space (LilyPond's lines here: 0.93 to 1.11 of their natural width).
    let lines = lines_of(&fixture("long-melody"));
    for (k, s) in systems.iter().enumerate() {
        let n = s.last_measure - s.first_measure + 1;
        let ragged_last = k + 1 == systems.len() && lines.last().is_some_and(|l| l.ragged);
        assert!((5..=9).contains(&n) || (ragged_last && n >= 3), "system {}..={}: {n} measures", s.first_measure, s.last_measure);
    }
    for l in &lines {
        assert!(l.force.abs() < 0.2, "{l:?}");
    }
    // At most fourteen single-staff systems a page (twelve at the plain distance, a few more
    // squeezed, as LilyPond's page of 13), and no widow page.
    assert!(eng.pages.iter().all(|p| p.systems.len() <= 14));
    assert!(eng.pages.len() == 1 || eng.pages.last().unwrap().systems.len() >= 3);
}
