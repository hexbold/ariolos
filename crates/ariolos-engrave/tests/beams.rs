//! Beams, stems and ties measured on the engraved scene of every fixture in `fixtures/m1` and of
//! small pieces: beam ends on legal quants and without wedges, slopes that follow the melody,
//! free stem lengths, equal figures with equal beams, flags clear of their heads, ties off the
//! staff lines and on the side away from the stem.

use std::path::PathBuf;

use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::{path_bounds, Font};
use ariolos_engrave::layout::beams::{quant, shorten, translation, wedge, Quant, MIN_FREE};
use ariolos_engrave::layout::Options;
use ariolos_engrave::scene::{Engraving, Item, PathCmd, Role, Shape, System};
use ariolos_engrave::{engrave, front};

/// The font [`engrave`] lays out with ([`ariolos_engrave::DEFAULT_FONT`], Emmentaler).
fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn fixtures() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m1");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .map(|p| (p.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
        .filter(|(_, src)| front::build(src).is_ok())
        .collect();
    out.sort();
    out
}

fn engrave_ok(src: &str) -> Engraving {
    engrave(src, &Options::default()).unwrap_or_else(|e| panic!("refused: {e}")).0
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

/// One beam group as drawn, in sp above its staff's middle line (y up).
#[derive(Debug)]
struct Group {
    /// +1 when the beam is above the heads.
    s: f32,
    /// Stem x and the head nearest the beam (y up), first to last.
    stems: Vec<(f32, f32)>,
    /// Beam polygons: x0, x1, centre at x0 and at x1.
    beams: Vec<(f32, f32, f32, f32)>,
    thickness: f32,
}

impl Group {
    fn primary(&self) -> (f32, f32, f32, f32) {
        let (x0, x1) = (self.stems[0].0, self.stems[self.stems.len() - 1].0);
        *self
            .beams
            .iter()
            .filter(|b| b.0 <= x0 + 0.1 && b.1 >= x1 - 0.1)
            .max_by(|a, b| (self.s * a.2).total_cmp(&(self.s * b.2)))
            .unwrap()
    }

    /// Centre of the primary beam at x.
    fn centre(&self, x: f32) -> f32 {
        let p = self.primary();
        p.2 + (p.3 - p.2) * (x - p.0) / (p.1 - p.0)
    }

    fn ends(&self) -> (f32, f32) {
        (self.centre(self.stems[0].0), self.centre(self.stems[self.stems.len() - 1].0))
    }

    /// Beams over the stem at x.
    fn count_at(&self, x: f32) -> usize {
        self.beams.iter().filter(|b| b.0 <= x + 0.01 && b.1 >= x - 0.01).count()
    }
}

fn groups(sys: &System, font: &ariolos_engrave::font::Font) -> Vec<Group> {
    let mut out = Vec::new();
    for (st, &top) in sys.staff_tops.iter().enumerate() {
        let mid = top + 2.0;
        let on = |i: &&Item| i.staff == Some(st as u16);
        let mut polys: Vec<&Vec<(f32, f32)>> = sys
            .items
            .iter()
            .filter(on)
            .filter(|i| i.role == Role::Beam)
            .filter_map(|i| match &i.shape {
                Shape::Polygon { points } => Some(points),
                _ => None,
            })
            .collect();
        polys.sort_by(|a, b| a[0].0.total_cmp(&b[0].0));
        let stems: Vec<(f32, f32, f32, Option<u32>)> = sys
            .items
            .iter()
            .filter(on)
            .filter(|i| i.role == Role::Stem)
            .filter_map(|i| match i.shape {
                Shape::Line { x0, y0, y1, .. } => Some((x0, y0, y1, i.element)),
                _ => None,
            })
            .collect();
        let heads: Vec<(f32, Option<u32>)> = sys
            .items
            .iter()
            .filter(on)
            .filter(|i| i.role == Role::NoteHead)
            .map(|i| {
                let b = item_bounds(&i.shape, font);
                ((b.y0 + b.y1) / 2.0, i.element)
            })
            .collect();
        // Beams of one group overlap in x and lie within a beam stack's height of each other;
        // the groups of two voices in the same bar overlap in x but not vertically.
        let centre = |q: &Vec<(f32, f32)>| (q[0].1 + q[1].1 + q[2].1 + q[3].1) / 4.0;
        let mut runs: Vec<Vec<&Vec<(f32, f32)>>> = Vec::new();
        for p in polys {
            let open = runs.iter_mut().find(|g| {
                let x1 = g.iter().map(|q| q[1].0).fold(f32::MIN, f32::max);
                p[0].0 <= x1 + 0.01 && g.iter().any(|q| (centre(q) - centre(p)).abs() <= 2.0)
            });
            match open {
                Some(g) => g.push(p),
                None => runs.push(vec![p]),
            }
        }
        for run in runs {
            let x0 = run.iter().map(|q| q[0].0).fold(f32::MAX, f32::min);
            let x1 = run.iter().map(|q| q[1].0).fold(f32::MIN, f32::max);
            // A stem of the group ends on an edge of one of its beams.
            let touches = |t: &&(f32, f32, f32, Option<u32>)| {
                run.iter().any(|q| {
                    if t.0 < q[0].0 - 0.1 || t.0 > q[1].0 + 0.1 {
                        return false;
                    }
                    let f = ((t.0 - q[0].0) / (q[1].0 - q[0].0)).clamp(0.0, 1.0);
                    let top = q[0].1 + f * (q[1].1 - q[0].1);
                    let bottom = q[3].1 + f * (q[2].1 - q[3].1);
                    (t.2 - top).abs() < 0.05 || (t.2 - bottom).abs() < 0.05
                })
            };
            let gs: Vec<_> = stems.iter().filter(|t| t.0 >= x0 - 0.1 && t.0 <= x1 + 0.1).filter(touches).collect();
            let up = gs[0].2 < gs[0].1;
            let thickness = (run[0][3].1 - run[0][0].1).abs();
            let stems = gs
                .iter()
                .map(|t| {
                    let near = heads
                        .iter()
                        .filter(|h| h.1 == t.3)
                        .map(|h| h.0)
                        .min_by(|a, b| (a - t.2).abs().total_cmp(&(b - t.2).abs()))
                        .unwrap();
                    (t.0, mid - near)
                })
                .collect();
            let beams = run
                .iter()
                .map(|q| {
                    let c0 = mid - (q[0].1 + q[3].1) / 2.0;
                    let c1 = mid - (q[1].1 + q[2].1) / 2.0;
                    (q[0].0, q[1].0, c0, c1)
                })
                .collect();
            out.push(Group { s: if up { 1.0 } else { -1.0 }, stems, beams, thickness });
        }
    }
    out
}

fn all_groups() -> Vec<(String, Group)> {
    let f = font();
    let mut out = Vec::new();
    for (name, src) in fixtures() {
        let eng = engrave_ok(&src);
        for p in &eng.pages {
            for s in &p.systems {
                out.extend(groups(s, f).into_iter().map(|g| (name.clone(), g)));
            }
        }
    }
    out
}

#[test]
fn beam_ends_sit_straddle_or_hang_without_wedges() {
    let d = font().defaults();
    let tr = translation(d);
    let mut checked = 0;
    for (name, g) in all_groups() {
        if g.thickness < d.beam_thickness - 0.01 {
            continue; // grace beams are not quantised
        }
        let (cl, cr) = g.ends();
        let rise = cr - cl;
        let n = g.stems.len();
        for (end, (x, c)) in [(true, (g.stems[0].0, cl)), (false, (g.stems[n - 1].0, cr))] {
            for level in 0..g.count_at(x) {
                let lc = c - g.s * level as f32 * tr;
                let q = quant(lc, d.beam_thickness, d.staff_line_thickness);
                assert_ne!(q, Quant::Sliver, "{name}: beam {level} at x {x:.2} centred {lc:.3}: {g:?}");
                if level < 2 {
                    assert!(!wedge(q, end, rise), "{name}: wedge at x {x:.2}, beam {level} {q:?}, rise {rise:.3}");
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 400, "{checked}");
}

#[test]
fn slopes_follow_the_melody_within_their_caps() {
    for (name, g) in all_groups() {
        let (cl, cr) = g.ends();
        let rise = cr - cl;
        let n = g.stems.len();
        let musical = g.stems[n - 1].1 - g.stems[0].1;
        assert!(rise * musical >= -1e-3, "{name}: rise {rise:.3} against the notes {musical}");
        assert!(rise.abs() <= musical.abs() + 1e-3, "{name}: rise {rise:.3} steeper than the notes {musical}");
        let cap = if n == 2 { 1.0 } else { 2.0 };
        assert!(rise.abs() <= cap + 1e-3, "{name}: rise {rise:.3} over {n} notes");
    }
}

#[test]
fn stems_keep_their_free_length() {
    let d = font().defaults();
    let tr = translation(d);
    for (name, g) in all_groups() {
        let scale = g.thickness / d.beam_thickness;
        for &(x, y) in &g.stems {
            let k = g.count_at(x).max(1) as u8;
            let innermost = g.centre(x) - g.s * f32::from(k - 1) * tr * scale - g.s * g.thickness / 2.0;
            let free = g.s * (innermost - y);
            let outward = g.s * y > 0.0 || (g.s > 0.0 && y == 0.0);
            let least = (MIN_FREE[usize::from(k > 1)] - if outward { shorten(k) } else { 0.0 }) * scale;
            assert!(free >= least - 1e-3, "{name}: stem at x {x:.2} with {k} beams has {free:.3} free, least {least}");
        }
    }
}

#[test]
fn three_beams_lengthen_the_stem() {
    // Gould (LilyPond issue 4765): the innermost of three or four beams stays as far from the
    // head as a sixteenth's second beam.
    let eng = engrave_ok(&piece(&["g'16 g'16 g'16 g'16 g'32 g'32 g'32 g'32 g'32 g'32 g'32 g'32 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'64 g'4"], "4/4"));
    let d = font().defaults();
    let tr = translation(d);
    let gs = groups(&eng.pages[0].systems[0], font());
    assert_eq!(gs.len(), 3);
    let free: Vec<f32> = gs
        .iter()
        .map(|g| {
            let (x, y) = g.stems[0];
            let k = g.count_at(x) as f32;
            g.s * (g.centre(x) - g.s * (k - 1.0) * tr - g.s * d.beam_thickness / 2.0 - y)
        })
        .collect();
    assert!(free[1] >= free[0] - 1e-3 && free[2] >= free[0] - 1e-3, "{free:?}");
    assert!(free.iter().all(|&f| f >= 2.0), "{free:?}");
}

#[test]
fn equal_figures_get_equal_beams() {
    // The same figure in bars of different density: the same slope and the same stem length.
    let eng = engrave_ok(&piece(
        &["c'8 e'8 g'8 e'8 d'8 f'8 a'8 f'8", "c'8 e'8 g'8 e'8 d'16 d'16 d'16 d'16 d'16 d'16 d'16 d'16", "e'8 g'8 b'8 c''8 e'8 g'8 b'8 c''8", "e'8 g'8 b'8 c''8 c''2"],
        "4/4",
    ));
    let gs: Vec<Group> = eng.pages[0].systems.iter().flat_map(|s| groups(s, font())).collect();
    let shape = |g: &Group| {
        let (cl, cr) = g.ends();
        ((cr - cl) * 1000.0).round() as i32 * 10000 + ((cl - g.stems[0].1) * 1000.0).round() as i32
    };
    let figure = |g: &Group| g.stems.iter().map(|s| ((s.1 - g.stems[0].1) * 2.0).round() as i32).collect::<Vec<_>>();
    for a in &gs {
        for b in &gs {
            if figure(a) == figure(b) && a.stems[0].1 == b.stems[0].1 && a.beams.len() == b.beams.len() {
                assert_eq!(shape(a), shape(b), "{a:?} vs {b:?}");
            }
        }
    }
}

#[test]
fn concave_figures_lie_flat() {
    let eng = engrave_ok(&piece(&["c'8 g'8 e'8 g'8 e'8 c''8 a'8 g'8"], "4/4"));
    let gs = groups(&eng.pages[0].systems[0], font());
    assert_eq!(gs.len(), 2);
    for g in gs {
        let (cl, cr) = g.ends();
        assert!((cr - cl).abs() < 1e-3, "{g:?}");
    }
}

#[test]
fn down_stem_flags_clear_their_heads() {
    let f = font();
    let mut checked = 0;
    for (name, src) in fixtures() {
        let eng = engrave_ok(&src);
        for p in &eng.pages {
            for s in &p.systems {
                for fl in s.items.iter().filter(|i| i.role == Role::Flag) {
                    let fb = item_bounds(&fl.shape, f);
                    let Some(stem) = s.items.iter().find(|i| i.role == Role::Stem && i.element == fl.element) else { continue };
                    let Shape::Line { y0, y1, .. } = stem.shape else { continue };
                    if y1 < y0 {
                        continue; // up stem: the flag stands beside its head
                    }
                    let grace = matches!(fl.shape, Shape::Glyph { scale, .. } if scale < 1.0);
                    for h in s.items.iter().filter(|i| i.role == Role::NoteHead && i.element == fl.element) {
                        let hb = item_bounds(&h.shape, f);
                        if !grace {
                            assert!(fb.y0 >= hb.y1 - 1e-3, "{name}: flag {fb:?} under head {hb:?}");
                        }
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 10, "{checked}");
}

#[test]
fn ties_keep_off_the_staff_lines() {
    // The ends and the thick middle of every tie keep white from the staff lines; a long tie's
    // flanks may cross a line on the way to a middle beyond it, as LilyPond's do.
    let half_line = font().defaults().staff_line_thickness / 2.0;
    let point = |p0: (f32, f32), c1: (f32, f32), c2: (f32, f32), p3: (f32, f32), t: f32| {
        let u = 1.0 - t;
        (
            u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p3.0,
            u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p3.1,
        )
    };
    let mut checked = 0;
    for (name, src) in fixtures() {
        let eng = engrave_ok(&src);
        for p in &eng.pages {
            for s in &p.systems {
                for t in s.items.iter().filter(|i| i.role == Role::Tie) {
                    let Shape::Path { cmds } = &t.shape else { continue };
                    let [PathCmd::Move(ax, ay), PathCmd::Cubic(o1x, o1y, o2x, o2y, bx, by), PathCmd::Line(cx, cy), PathCmd::Cubic(i1x, i1y, i2x, i2y, dx, dy), ..] = cmds[..] else {
                        panic!("{name}: not a tie crescent")
                    };
                    let top = s.staff_tops[usize::from(t.staff.unwrap())];
                    let outer = point((ax, ay), (o1x, o1y), (o2x, o2y), (bx, by), 0.5);
                    let inner = point((cx, cy), (i1x, i1y), (i2x, i2y), (dx, dy), 0.5);
                    // (ink from, ink to) at the start, the end and the middle, staff y.
                    for (what, a, b) in [("start", ay, dy), ("end", by, cy), ("middle", outer.1, inner.1)] {
                        let (y0, y1) = (a.min(b) - top, a.max(b) - top);
                        if y1 < -0.5 || y0 > 4.5 {
                            continue;
                        }
                        for line in 0..5 {
                            let l = line as f32;
                            let white = if l < y0 { y0 - (l + half_line) } else if l > y1 { (l - half_line) - y1 } else { -1.0 };
                            assert!(white >= 0.09, "{name}: tie {what} {y0:.3}..{y1:.3} meets line {line} ({white:.3})");
                        }
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 50, "{checked}");
}

#[test]
fn ties_of_one_chord_do_not_touch() {
    let mut pairs = 0;
    for (name, src) in fixtures() {
        let eng = engrave_ok(&src);
        for p in &eng.pages {
            for s in &p.systems {
                let ties: Vec<(Option<u32>, ariolos_engrave::scene::Rect)> = s
                    .items
                    .iter()
                    .filter(|i| i.role == Role::Tie)
                    .filter_map(|i| match &i.shape {
                        Shape::Path { cmds } => Some((i.element, path_bounds(cmds).unwrap())),
                        _ => None,
                    })
                    .collect();
                for (i, a) in ties.iter().enumerate() {
                    for b in &ties[i + 1..] {
                        if a.0 != b.0 || a.1.x1 <= b.1.x0 || b.1.x1 <= a.1.x0 {
                            continue;
                        }
                        assert!(a.1.y1 <= b.1.y0 || b.1.y1 <= a.1.y0, "{name}: ties {:?} and {:?} touch", a.1, b.1);
                        pairs += 1;
                    }
                }
            }
        }
    }
    assert!(pairs >= 5, "{pairs}");
}

#[test]
fn single_ties_curve_away_from_the_stem() {
    let f = font();
    let eng = engrave_ok(&piece(&["c''2~ c''2", "e'2~ e'2", "g'4~ g'4 d''4~ d''4", "f''1~", "f''1"], "4/4"));
    let s = &eng.pages[0].systems[0];
    let ties: Vec<&Item> = s.items.iter().filter(|i| i.role == Role::Tie).collect();
    assert!(ties.len() >= 5);
    for t in ties {
        let tb = item_bounds(&t.shape, f);
        let head = s.items.iter().find(|i| i.role == Role::NoteHead && i.element == t.element).unwrap();
        let hb = item_bounds(&head.shape, f);
        let below = (tb.y0 + tb.y1) / 2.0 > (hb.y0 + hb.y1) / 2.0;
        match s.items.iter().find(|i| i.role == Role::Stem && i.element == t.element).map(|i| &i.shape) {
            Some(Shape::Line { y0, y1, .. }) => assert_eq!(below, y1 < y0, "tie {tb:?} head {hb:?}"),
            // Whole notes: away from the middle line (f'' is above it).
            _ => assert!(!below, "tie {tb:?} head {hb:?}"),
        }
    }
}

#[test]
fn crossed_beams_and_stems_leave_opposite_heads_and_signs_clear() {
    use ariolos_engrave::font::MusicFont;
    let sources = [
        (include_str!("fixtures/m4/crossed-voices-beam.ly"), 4, 24),
        (include_str!("fixtures/m4/crossed-voices-beams.ly"), 8, 32),
    ];
    for (src, beams, stems) in sources {
        for music in [MusicFont::Emmentaler, MusicFont::Bravura] {
            for opts in [Options::default(), Options::endless()] {
                let (score, warnings) = ariolos_engrave::engrave_with_font(src, &opts, music).unwrap();
                assert!(warnings.is_empty(), "{warnings:?}");
                let mut counts = (0, 0);
                for sys in score.pages.iter().flat_map(|p| &p.systems) {
                    let up = |it: &Item| score.address(&it.addr).starts_with("n:up.");
                    for it in sys.items.iter().filter(|i| matches!(i.role, Role::Beam | Role::Stem)) {
                        let above = up(it);
                        let a = item_bounds(&it.shape, music.font());
                        if it.role == Role::Beam { counts.0 += 1; } else { counts.1 += 1; }
                        for other in sys.items.iter().filter(|i| matches!(i.role, Role::NoteHead | Role::Accidental) && up(i) != above) {
                            let b = item_bounds(&other.shape, music.font());
                            let (left, right) = (a.x0.max(b.x0), a.x1.min(b.x1));
                            if right <= left + 0.001 { continue; }
                            if it.role == Role::Stem {
                                assert!(a.y1 <= b.y0 || b.y1 <= a.y0, "{music:?}: {a:?} meets {b:?}");
                                continue;
                            }
                            // The slanted inner edge is nearest one corner of the glyph box.
                            let Shape::Polygon { points: p } = &it.shape else { panic!("expected beam") };
                            for x in [left, right] {
                                let f = (x - p[3].0) / (p[2].0 - p[3].0);
                                let y = p[3].1 + f * (p[2].1 - p[3].1);
                                let gap = if above { b.y0 - y } else { y - b.y1 };
                                assert!(gap >= 0.245, "{music:?}: {p:?}, {b:?}, gap {gap}");
                            }
                        }
                    }
                }
                assert_eq!(counts, (beams, stems));
            }
        }
    }
}
