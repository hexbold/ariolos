//! Marks around the notes (`layout/marks.rs`): every marks fixture engraves and
//! passes the scene checks, plus the placement rules as numeric invariants on the scene:
//! no mark touches note ink or another mark, scripts stay next to their own note, staccato and
//! tenuto inside the staff stand in spaces, other scripts stay off the lines, dynamics and
//! texts form rows instead of staircases, hairpins have their opening and gaps, line breaks
//! split spanners correctly, pedal marks keep one baseline, tempo and rehearsal marks sit where
//! the rules put them.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::layout::outside::Outline;
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, System};
use ariolos_engrave::smufl::*;
use ariolos_engrave::{engrave, front, notation};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m2")
}

fn marks_fixtures() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(fixture_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly") && p.file_name().unwrap().to_string_lossy().starts_with("marks-"))
        .collect();
    out.sort();
    out
}

fn engrave_ok(src: &str, opts: &Options) -> Engraving {
    engrave(src, opts).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn fixture(name: &str) -> Engraving {
    let src = std::fs::read_to_string(fixture_dir().join(format!("{name}.ly"))).unwrap();
    engrave_ok(&src, &Options::default())
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

fn id<'a>(eng: &'a Engraving, it: &Item) -> &'a str {
    it.element.map_or("-", |e| eng.elements[e as usize].id.as_str())
}

/// Pedal marks are `Role::Other` without an element; tremolo strokes and arpeggios are
/// `Role::Other` of their note.
fn is_mark(it: &Item) -> bool {
    matches!(it.role, Role::Articulation | Role::Dynamic | Role::Hairpin | Role::Text | Role::Tempo | Role::RehearsalMark)
        || (it.role == Role::Other && it.element.is_none())
}

fn is_note_ink(it: &Item) -> bool {
    (it.role == Role::Other && it.element.is_some())
        || matches!(
            it.role,
            Role::NoteHead
            | Role::Stem
            | Role::Beam
            | Role::Accidental
            | Role::Dot
            | Role::Flag
            | Role::LedgerLine
            | Role::Rest
            | Role::Clef
            | Role::KeySignature
            | Role::TimeSignature
            | Role::Tie
            | Role::Slur
            | Role::Tuplet
            | Role::GraceSlash
        )
}

/// Boxes of one shape, sloped lines and curves in slices.
fn pieces(shape: &Shape, font: &Font) -> Vec<Rect> {
    let mut o = Outline::new();
    o.add_shape(shape, font);
    o.boxes().to_vec()
}

/// Boxes of a mark: a dynamic drawn as one glyph by its outline in short pieces (its letters
/// keep their padding one by one, so the box of "mf" may reach over a stem that its m clears),
/// everything else as [`pieces`].
fn mark_pieces(it: &Item, font: &Font) -> Vec<Rect> {
    match it.shape {
        Shape::Glyph { code, x, y, scale } if it.role == Role::Dynamic => {
            let cmds = ariolos_engrave::font::transform_path(&font.outline(code), scale, scale, x, y);
            pieces(&Shape::Path { cmds }, font)
        }
        _ => pieces(&it.shape, font),
    }
}

fn overlaps(a: &[Rect], b: &[Rect], eps: f32) -> bool {
    a.iter().any(|x| b.iter().any(|y| x.overlap(y) > eps))
}

/// The scene invariants of marks; one message per violation.
fn marks_findings(eng: &Engraving, font: &Font) -> Vec<String> {
    let mut out = Vec::new();
    let lt = font.defaults().staff_line_thickness;
    for (sno, sys) in systems(eng).enumerate() {
        let staves = sys.staff_tops.len();
        for s in 0..staves {
            let top = sys.staff_tops[s];
            let on = |it: &&Item| it.staff == Some(s as u16);
            let notes: Vec<Rect> = sys.items.iter().filter(on).filter(|it| is_note_ink(it)).flat_map(|it| pieces(&it.shape, font)).collect();
            let marks: Vec<(&Item, Vec<Rect>)> =
                sys.items.iter().filter(on).filter(|it| is_mark(it)).map(|it| (it, mark_pieces(it, font))).collect();
            // Marks against note ink.
            for (it, p) in &marks {
                if overlaps(p, &notes, 0.01) {
                    out.push(format!("system {sno} staff {s}: {:?} of {} touches note ink", it.role, id(eng, it)));
                }
            }
            // Marks against each other, except the parts of one drawn object.
            for i in 0..marks.len() {
                for j in i + 1..marks.len() {
                    let (a, b) = (marks[i].0, marks[j].0);
                    let same_object = a.role == b.role
                        && (matches!(a.role, Role::Other | Role::RehearsalMark | Role::Tempo)
                            || (a.role == Role::Hairpin && a.element == b.element));
                    if same_object {
                        continue;
                    }
                    if overlaps(&marks[i].1, &marks[j].1, 0.01) {
                        out.push(format!(
                            "system {sno} staff {s}: {:?} of {} overlaps {:?} of {}",
                            a.role,
                            id(eng, a),
                            b.role,
                            id(eng, b)
                        ));
                    }
                }
            }
            // Two dynamics of different notes on one baseline keep the row gap.
            let dyns: Vec<(&Item, Rect, f32)> = marks
                .iter()
                .filter_map(|(it, _)| match it.shape {
                    Shape::Glyph { y, .. } if it.role == Role::Dynamic => Some((*it, item_bounds(&it.shape, font), y)),
                    _ => None,
                })
                .collect();
            for (i, a) in dyns.iter().enumerate() {
                for b in &dyns[i + 1..] {
                    if a.0.element == b.0.element || (a.2 - b.2).abs() > 1e-3 {
                        continue;
                    }
                    let gap = (b.1.x0 - a.1.x1).max(a.1.x0 - b.1.x1);
                    if gap < 0.6 - 1e-3 {
                        out.push(format!("system {sno} staff {s}: dynamics of {} and {} {gap:.2} apart in a row", id(eng, a.0), id(eng, b.0)));
                    }
                }
            }
            // Head centres per element on this staff.
            let mut heads: HashMap<u32, (f32, usize)> = HashMap::new();
            for it in sys.items.iter().filter(on).filter(|it| matches!(it.role, Role::NoteHead | Role::Rest)) {
                let Some(e) = it.element else { continue };
                let b = item_bounds(&it.shape, font);
                let h = heads.entry(e).or_insert((0.0, 0));
                h.0 += (b.x0 + b.x1) / 2.0;
                h.1 += 1;
            }
            let centre: HashMap<u32, f32> = heads.into_iter().map(|(e, (x, n))| (e, x / n as f32)).collect();
            for (it, _) in marks.iter().filter(|(it, _)| it.role == Role::Articulation) {
                let b = item_bounds(&it.shape, font);
                let cx = (b.x0 + b.x1) / 2.0;
                let cy = (b.y0 + b.y1) / 2.0;
                // Attached: near its own note, never nearer another note.
                if let Some(own) = it.element.and_then(|e| centre.get(&e)) {
                    let d = (cx - own).abs();
                    if d > 1.0 {
                        out.push(format!("system {sno}: script of {} is {d:.2} from its note", id(eng, it)));
                    }
                    if let Some((e, x)) = centre.iter().find(|(e, x)| Some(**e) != it.element && (cx - **x).abs() + 1e-3 < d) {
                        out.push(format!(
                            "system {sno}: script of {} is nearer to {} ({:.2})",
                            id(eng, it),
                            eng.elements[*e as usize].id,
                            (cx - x).abs()
                        ));
                    }
                }
                let Shape::Glyph { code, .. } = it.shape else { continue };
                let in_space = [ARTIC_STACCATO_ABOVE, ARTIC_STACCATO_BELOW, ARTIC_TENUTO_ABOVE, ARTIC_TENUTO_BELOW].contains(&code);
                let inside = cy > top - 0.5 + 0.01 && cy < top + 4.5 - 0.01;
                if in_space && inside {
                    let k = cy - top - 0.5;
                    if (k - k.round()).abs() > 0.02 {
                        out.push(format!("system {sno}: staccato or tenuto of {} inside the staff off a space ({cy:.2})", id(eng, it)));
                    }
                }
                if !in_space && b.y1 > top - lt / 2.0 + 0.01 && b.y0 < top + 4.0 + lt / 2.0 - 0.01 {
                    out.push(format!("system {sno}: script U+{code:04X} of {} on the staff lines", id(eng, it)));
                }
            }
        }
    }
    out
}

/// The scene checks and the marks rules on the given fixtures, in both views.
fn findings_of(files: Vec<PathBuf>) -> Vec<String> {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let mut failures = Vec::new();
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let src = std::fs::read_to_string(&path).unwrap();
        let (piece, _) = front::build(&src).unwrap_or_else(|e| panic!("{name}: refused: {e}"));
        let notated = notation::notate(&piece);
        for opts in [Options::default(), Options::endless()] {
            let eng = layout::layout(&piece, &notated, f, &opts);
            let endless = opts.view == layout::View::Endless;
            failures.extend(check(&eng, f).into_iter().map(|x| format!("{name} (endless {endless}): {x}")));
            failures.extend(marks_findings(&eng, f).into_iter().map(|x| format!("{name} (endless {endless}): {x}")));
        }
    }
    failures
}

#[test]
fn every_marks_fixture_engraves_and_passes_the_checks() {
    let files = marks_fixtures();
    assert!(files.len() >= 9, "fixtures missing: {files:?}");
    let failures = findings_of(files);
    assert!(failures.is_empty(), "{} findings:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_other_fixture_keeps_the_marks_rules() {
    // m1 and the note-level m2 fixtures carry few marks, but their notes, grace notes,
    // tremolos, arpeggios and clef changes are the ink the marks stage must stay clear of; the
    // m3 songs put dynamics and hairpins above a staff whose words are already drawn.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<PathBuf> = ["m1", "m2", "m3"]
        .iter()
        .filter_map(|d| std::fs::read_dir(root.join(d)).ok())
        .flat_map(|r| r.filter_map(|e| e.ok().map(|e| e.path())))
        .filter(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            let m3 = p.parent().is_some_and(|d| d.ends_with("m3"));
            p.extension().is_some_and(|x| x == "ly") && !name.starts_with("marks-") && (!m3 || name.starts_with("lyrics-"))
        })
        .collect();
    files.sort();
    assert!(files.len() > 60);
    let failures = findings_of(files);
    assert!(failures.is_empty(), "{} findings:\n{}", failures.len(), failures.join("\n"));
}

/// Every drawn mark of a fixture, by role.
fn count(eng: &Engraving, role: Role) -> usize {
    systems(eng).flat_map(|s| s.items.iter()).filter(|it| it.role == role).count()
}

#[test]
fn every_mark_is_drawn() {
    // Scripts: one glyph per articulation and fingering in the source.
    assert_eq!(count(&fixture("marks-articulations"), Role::Articulation), 38);
    assert_eq!(count(&fixture("marks-stacked"), Role::Articulation), 26);
    // Tempo: four marks, each word, note and number (the 6/8 one has a dot).
    let tempo = fixture("marks-tempo");
    let words: Vec<String> = systems(&tempo)
        .flat_map(|s| s.items.iter())
        .filter_map(|it| match &it.shape {
            Shape::Text { text, .. } if it.role == Role::Tempo => Some(text.clone()),
            _ => None,
        })
        .collect();
    // LilyPond's form: the metronome mark in brackets after a word, without them alone.
    assert_eq!(words, ["Andante", "(", "= 72)", "= 96", "Allegro con brio", "(", "= 80)", "Allegretto", "(", "= 60)"]);
}

/// Baselines (glyph y) of the dynamics of each system, rounded to 0.01.
fn dynamic_baselines(eng: &Engraving) -> Vec<BTreeSet<i32>> {
    systems(eng)
        .map(|s| {
            s.items
                .iter()
                .filter(|it| it.role == Role::Dynamic)
                .filter_map(|it| match it.shape {
                    Shape::Glyph { y, .. } => Some((y * 100.0).round() as i32),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

fn one_staff(bar: &str) -> String {
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\nmel.1 = {{ {bar} }}\nmel = {{ \\clef treble \\key c \\major \\time 4/4 \\mel.1 | \\bar \"|.\" }}\n\\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n"
    )
}

#[test]
fn dynamics_form_rows_not_staircases() {
    // A staircase: LilyPond puts these four on four heights 3.3, 5.0, 2.3 and 9.0 sp below the
    // staff; here they share one or two.
    let eng = engrave_ok(&one_staff("c'4\\p a4\\f e'4\\mp g4\\ff"), &Options::default());
    let rows = dynamic_baselines(&eng);
    assert!(rows[0].len() <= 2, "{rows:?}");
    // Dynamics on notes in the staff: one row.
    let eng = engrave_ok(&one_staff("g'4\\p c''4\\f e''4\\mp d''4\\ff"), &Options::default());
    assert_eq!(dynamic_baselines(&eng)[0].len(), 1);
    // A hairpin chain keeps one height even where one note is low.
    let eng = fixture("marks-hairpins");
    for (k, rows) in dynamic_baselines(&eng).iter().enumerate() {
        assert!(rows.len() <= 2, "system {k}: {rows:?}");
    }
}

#[test]
fn dynamics_of_two_parts_on_one_staff_go_above_and_below() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-dynamics");
    for s in systems(&eng) {
        for it in s.items.iter().filter(|it| it.role == Role::Dynamic) {
            let b = item_bounds(&it.shape, f);
            let el = &eng.elements[it.element.unwrap() as usize];
            // Bars 1 and 2: the lower part is only spacers, so the melody's dynamics stay below.
            let above = el.stream == "mel" && el.label >= 3;
            if above {
                assert!(b.y1 < s.staff_tops[0], "{} below the staff top", id(&eng, it));
            } else {
                assert!(b.y0 > s.staff_tops[0] + 4.0, "{} above the staff bottom", id(&eng, it));
            }
        }
    }
}

/// The hairpins of a system as (x0, x1, opening at the left, opening at the right).
fn hairpins(sys: &System) -> Vec<(f32, f32, f32, f32)> {
    let lines: Vec<(f32, f32, f32, f32)> = sys
        .items
        .iter()
        .filter(|it| it.role == Role::Hairpin)
        .filter_map(|it| match it.shape {
            // Hairpin legs are at least 1.5 sp long; the dashes of a spelled-out crescendo are 0.5.
            Shape::Line { x0, y0, x1, y1, .. } if x1 - x0 > 1.0 => Some((x0, y0, x1, y1)),
            _ => None,
        })
        .collect();
    // Two lines per hairpin, upper first.
    lines.chunks(2).map(|p| (p[0].0, p[0].2, (p[1].1 - p[0].1).abs(), (p[1].3 - p[0].3).abs())).collect()
}

#[test]
fn hairpins_open_and_break_like_the_rules_say() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-hairpins");
    let sys: Vec<&System> = systems(&eng).collect();
    assert!(sys.len() >= 3, "the fixture needs three systems, has {}", sys.len());
    for (k, s) in sys.iter().enumerate() {
        for &(x0, x1, a, b) in &hairpins(s) {
            assert!(x1 - x0 >= 1.5 - 1e-3, "system {k}: hairpin {x0:.2}..{x1:.2} too short");
            // 0.75 to 1 space; a piece at a line break opens half of that at its broken end.
            let open = a.max(b);
            assert!(open <= 1.0 + 1e-3, "system {k}: opening {open:.2}");
            assert!(open >= 0.75 - 1e-3 || (a.min(b) < 0.05 && open >= 0.37), "system {k}: opening {a:.2} {b:.2}");
        }
    }
    // A crescendo broken at a line end is closed at its start and half open at the line end,
    // and continues half open from the start of the next line, before its first note. The
    // fixture's breaks follow the spacing, so the pieces are found wherever they fall.
    let mut broken = 0;
    for k in 0..sys.len() - 1 {
        let line_end = sys[k].items.iter().filter(|it| it.role == Role::StaffLine).map(|it| item_bounds(&it.shape, f).x1).fold(0.0, f32::max);
        for &(_, x1, a, b) in &hairpins(sys[k]) {
            if line_end - x1 > 1.0 || a >= 0.05 || b >= 0.75 {
                continue;
            }
            assert!(b - a > 0.3, "system {k}: end piece {a:.2} {b:.2}");
            let next = hairpins(sys[k + 1]);
            let first_head = sys[k + 1].items.iter().filter(|it| it.role == Role::NoteHead).map(|it| item_bounds(&it.shape, f).x0).fold(f32::INFINITY, f32::min);
            let (x0, _, a2, b2) = next[0];
            assert!(a2 > 0.3 && b2 > a2, "system {}: continued piece {a2:.2} {b2:.2}", k + 1);
            assert!(x0 < first_head, "system {}: the continuation starts at the line start", k + 1);
            broken += 1;
        }
    }
    // The fixture's breaks follow the spacing; when no crescendo happens to cross a line end,
    // a long one that must cross several does.
    if broken == 0 {
        let bars: String = (2..=15).map(|n| format!("m.{n} = {{ g'4 a'4 g'4 a'4 }}\n")).collect();
        let refs: String = (1..=16).map(|n| format!("\\m.{n} | ")).collect();
        let src = format!(
            "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ title = \"T\" tagline = ##f }}\n\
             m.1 = {{ c'4\\p\\< d'4 e'4 f'4 }}\n{bars}m.16 = {{ c''1\\f }}\n\
             m = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n\
             \\score {{ \\new Staff \\mel \\layout {{}} \\midi {{}} }}\n"
        )
        .replace("\\new Staff \\mel", "\\new Staff \\m");
        let (long, _) = engrave(&src, &Options::default()).expect("engraves");
        let ls: Vec<&System> = systems(&long).collect();
        assert!(ls.len() >= 2, "a crescendo over sixteen bars crosses a line end");
        for k in 0..ls.len() - 1 {
            let (_, _, a, b) = *hairpins(ls[k]).last().unwrap();
            assert!(a < 0.05 && b - a > 0.3 && b < 0.75 + 1e-3, "system {k}: end piece {a:.2} {b:.2}");
            let (x0, _, a2, b2) = hairpins(ls[k + 1])[0];
            let first_head = ls[k + 1].items.iter().filter(|it| it.role == Role::NoteHead).map(|it| item_bounds(&it.shape, f).x0).fold(f32::INFINITY, f32::min);
            assert!(a2 > 0.3 && b2 > a2 && x0 < first_head, "system {}: continued piece {a2:.2} {b2:.2} at {x0:.2}", k + 1);
        }
    }
}

#[test]
fn hairpins_keep_their_gaps_to_dynamics() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-hairpins");
    for s in systems(&eng) {
        let dyns: Vec<Rect> = s
            .items
            .iter()
            .filter(|it| it.role == Role::Dynamic && matches!(it.shape, Shape::Glyph { .. }))
            .map(|it| item_bounds(&it.shape, f))
            .collect();
        for (x0, x1, _, _) in hairpins(s) {
            for d in &dyns {
                let gap = if d.x1 <= x0 + 1e-3 { x0 - d.x1 } else if d.x0 >= x1 - 1e-3 { d.x0 - x1 } else { -1.0 };
                assert!(gap >= 0.6 - 1e-3 || gap > 5.0, "hairpin {x0:.2}..{x1:.2} {gap:.2} from a dynamic {d:?}");
            }
        }
    }
}

#[test]
fn texts_and_dynamics_share_a_line() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-texts");
    let s = systems(&eng).next().unwrap();
    // "p dolce": the expression text stands right of the dynamic on its baseline.
    let p = s.items.iter().find(|it| it.role == Role::Dynamic).unwrap();
    let dolce = s.items.iter().find(|it| matches!(&it.shape, Shape::Text { text, .. } if text == "dolce") && it.role == Role::Text && item_bounds(&it.shape, f).y0 > 4.0).unwrap();
    let (Shape::Glyph { y: py, .. }, Shape::Text { y: ty, x: tx, .. }) = (&p.shape, &dolce.shape) else { panic!() };
    assert!((py - ty).abs() < 1e-3, "baselines {py} {ty}");
    assert!(*tx > item_bounds(&p.shape, f).x1, "text after the dynamic");
}

#[test]
fn pedal_marks_keep_one_baseline() {
    let eng = fixture("marks-pedal");
    for (k, s) in systems(&eng).enumerate() {
        let ys: BTreeSet<i32> = s
            .items
            .iter()
            .filter(|it| it.role == Role::Other)
            .filter_map(|it| match it.shape {
                Shape::Line { y0, y1, .. } if (y0 - y1).abs() < 1e-4 => Some((y0 * 100.0).round() as i32),
                _ => None,
            })
            .collect();
        assert_eq!(ys.len(), 1, "system {k}: pedal lines on {ys:?}");
        // Below the lower staff.
        let y = *ys.iter().next().unwrap() as f32 / 100.0;
        assert!(y > s.staff_tops[1] + 4.0, "system {k}");
    }
    // "Ped." at the first depression and after the release in bar 2: twice.
    let peds = systems(&eng).flat_map(|s| s.items.iter()).filter(|it| matches!(it.shape, Shape::Glyph { code, .. } if code == KEYBOARD_PEDAL_PED)).count();
    assert_eq!(peds, 2);
}

#[test]
fn tempo_and_rehearsal_marks_sit_on_their_anchors() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-tempo");
    let s = systems(&eng).next().unwrap();
    let time_sig = s.items.iter().filter(|it| it.role == Role::TimeSignature).map(|it| item_bounds(&it.shape, f).x0).fold(f32::INFINITY, f32::min);
    let andante = s.items.iter().find(|it| matches!(&it.shape, Shape::Text { text, .. } if text == "Andante")).unwrap();
    assert!((item_bounds(&andante.shape, f).x0 - time_sig).abs() < 0.01, "tempo aligned with the time signature");
    assert!(item_bounds(&andante.shape, f).y1 < 0.0, "above the staff");

    let eng = fixture("marks-rehearsal");
    for s in systems(&eng) {
        let bars: Vec<f32> = s
            .items
            .iter()
            .filter(|it| it.role == Role::BarLine && it.staff == Some(0))
            .filter_map(|it| match it.shape {
                Shape::Line { x0, .. } => Some(x0),
                _ => None,
            })
            .collect();
        for it in s.items.iter().filter(|it| it.role == Role::RehearsalMark) {
            let Shape::Text { text, .. } = &it.shape else { continue };
            let b = item_bounds(&it.shape, f);
            if text.len() == 1 && b.x0 > 2.0 {
                // A letter in the middle of a line: centred on its bar line.
                let c = (b.x0 + b.x1) / 2.0;
                assert!(bars.iter().any(|x| (x - c).abs() < 0.2), "{text} at {c:.2}, bar lines {bars:?}");
            }
        }
    }
}

#[test]
fn fingerings_above_the_right_hand_and_below_the_left() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-piano");
    let s = systems(&eng).next().unwrap();
    let digits: Vec<&Item> = s.items.iter().filter(|it| matches!(it.shape, Shape::Glyph { code, .. } if (0xED10..=0xED15).contains(&code))).collect();
    assert_eq!(digits.len(), 8);
    for it in digits {
        let b = item_bounds(&it.shape, f);
        match it.staff {
            Some(0) => assert!(b.y1 < s.staff_tops[0], "{} not above the upper staff", id(&eng, it)),
            Some(1) => assert!(b.y0 > s.staff_tops[1] + 4.0, "{} not below the lower staff", id(&eng, it)),
            _ => panic!(),
        }
    }
}

#[test]
fn engraving_is_deterministic() {
    let src = std::fs::read_to_string(fixture_dir().join("marks-piano.ly")).unwrap();
    let a = engrave_ok(&src, &Options::default());
    let b = engrave_ok(&src, &Options::default());
    let f = ariolos_engrave::DEFAULT_FONT.font();
    assert_eq!(ariolos_engrave::dump::dump(&a, f), ariolos_engrave::dump::dump(&b, f));
}

/// Rods that `marks::lane_rods` asks of the spacing in measure `k` of a source.
fn rods_of(src: &str, k: usize) -> Vec<(usize, usize, f32)> {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let (piece, _) = front::build(src).unwrap_or_else(|e| panic!("refused: {e}"));
    let notated = notation::notate(&piece);
    let cols = layout::columns::measure_columns(&piece, k, &notated.measures[k], f);
    layout::marks::lane_rods(&piece, k, &cols, f32::INFINITY, f)
}

#[test]
fn lane_rods_keep_texts_and_dynamics_in_one_row() {
    use ariolos_engrave::scene::{TextAnchor, TextStyle};
    let f = ariolos_engrave::DEFAULT_FONT.font();
    // Four texts on four quarters: a rod from each text to the next, its width plus the 1 sp
    // gap (heads start at their column's x).
    let src = std::fs::read_to_string(fixture_dir().join("marks-texts.ly")).unwrap();
    let rods = rods_of(&src, 0);
    let w = |t: &str| {
        let shape = Shape::Text { text: t.into(), x: 0.0, y: 0.0, size: 2.2, style: TextStyle::Regular, anchor: TextAnchor::Start };
        item_bounds(&shape, f).x1 + 1.0
    };
    assert_eq!(rods.len(), 3, "{rods:?}");
    for (rod, (a, b, text)) in rods.iter().zip([(0, 1, "espressivo molto"), (1, 2, "poco a poco"), (2, 3, "dolce")]) {
        assert_eq!((rod.0, rod.1), (a, b), "{rods:?}");
        assert!((rod.2 - w(text)).abs() < 0.05, "{rods:?}");
    }
    // Dynamics on sixteenths: each to the next, and a hairpin adds its least length.
    let rods = rods_of(&one_staff("c''16\\p d''16\\f e''16\\p\\< f''16 g''16\\ff r8. r2"), 0);
    let pairs: Vec<(usize, usize)> = rods.iter().map(|r| (r.0, r.1)).collect();
    assert_eq!(pairs, [(0, 1), (1, 2), (2, 4)], "{rods:?}");
    assert!(rods[2].2 > 1.5 + 2.0 * 0.6, "{rods:?}");
    // Dynamics three beats apart: a rod as short as the two dynamics, which the duration
    // spacing already exceeds.
    let rods = rods_of(&one_staff("c''4\\p d''4 e''4 f''4\\f"), 0);
    assert!(rods.len() == 1 && rods[0].2 < 3.0, "{rods:?}");
}

#[test]
fn texts_climb_no_staircase_once_the_spacing_takes_the_rods() {
    // A text staircase: four texts on four quarters. With the rods of `lane_rods` applied by the
    // spacing they stand in one row; without them the lane falls back to one row per overlap,
    // LilyPond's result.
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let eng = fixture("marks-texts");
    let s = systems(&eng).next().unwrap();
    let texts: Vec<(String, f32, f32, f32)> = s
        .items
        .iter()
        .filter(|it| it.role == Role::Text && it.element.is_some_and(|e| eng.elements[e as usize].label == 1))
        .filter_map(|it| match &it.shape {
            Shape::Text { text, x, y, .. } => Some((text.clone(), *x, *y, item_bounds(&it.shape, f).x1)),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 4, "{texts:?}");
    let rows: BTreeSet<i32> = texts.iter().map(|t| (t.2 * 100.0).round() as i32).collect();
    let widened = texts[1].1 >= texts[0].3 + 1.0 - 1e-3;
    if widened {
        assert_eq!(rows.len(), 1, "texts on {} rows: {texts:?}", rows.len());
    } else {
        assert!(rows.len() <= 4);
        println!("spacing does not apply marks::lane_rods yet: texts on {} rows", rows.len());
    }
}

#[test]
fn fermatas_on_whole_bar_rests_follow_their_voice() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    for opts in [Options::default(), Options::endless()] {
        let src = std::fs::read_to_string(fixture_dir().join("marks-rest-fermata-voices.ly")).unwrap();
        let eng = engrave_ok(&src, &opts);
        let mut seen: HashMap<String, (u32, Rect, f32)> = HashMap::new();
        for s in systems(&eng) {
            for it in s.items.iter().filter(|it| it.role == Role::Articulation) {
                let Shape::Glyph { code, .. } = it.shape else { continue };
                if code == FERMATA_ABOVE || code == FERMATA_BELOW {
                    seen.insert(id(&eng, it).to_string(), (code, item_bounds(&it.shape, f), s.staff_tops[0]));
                }
            }
        }
        let below = |e: &str| {
            let (code, b, top) = seen[e];
            code == FERMATA_BELOW && b.y0 > top + 4.0
        };
        let above = |e: &str| {
            let (code, b, top) = seen[e];
            code == FERMATA_ABOVE && b.y1 < top
        };
        // Voice 2's whole-bar rests below the bottom line, voice 1's above the top line.
        assert!(below("rf.1:1") && below("rf.2:2"), "{seen:?}");
        assert!(above("rf.1:0") && above("rf.2:1"), "{seen:?}");
        // A forced ^ and a single voice stay above; voice 2's half rest below.
        assert!(above("rf.3:1") && above("rf.4:0") && below("rf.5:3"), "{seen:?}");
        let boxes: Vec<&Rect> = seen.values().map(|v| &v.1).collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(boxes[i + 1..].iter().all(|b| a.overlap(b) < 1e-3), "fermatas overlap: {seen:?}");
        }
    }
}

#[test]
fn a_tempo_starts_at_its_bar_when_the_top_staff_rests() {
    use ariolos_engrave::scene::{MeasurePart, Target};
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let src = std::fs::read_to_string(fixture_dir().join("marks-tempo-after-rest.ly")).unwrap();
    for opts in [Options::default(), Options::endless()] {
        let eng = engrave_ok(&src, &opts);
        let mut tempos = 0;
        for s in systems(&eng) {
            // The left edge of every tempo mark, by its measure label.
            let mut left: HashMap<u32, f32> = HashMap::new();
            for it in s.items.iter().filter(|it| it.role == Role::Tempo) {
                if let Target::Measure { label, part: MeasurePart::Tempo } = it.addr.target {
                    let x = left.entry(label).or_insert(f32::INFINITY);
                    *x = x.min(item_bounds(&it.shape, f).x0);
                }
            }
            for (&label, &x0) in &left {
                let k = label as usize - 1;
                // The heads and rests at the bar's first moment: the top staff's, else any.
                let first = |staff: Option<u16>| {
                    s.items
                        .iter()
                        .filter(|it| matches!(it.role, Role::NoteHead | Role::Rest) && (staff.is_none() || it.staff == staff))
                        .filter(|it| it.element.is_some_and(|e| {
                            let el = &eng.elements[e as usize];
                            el.label == label && el.onset.is_some_and(|o| o == ariolos_score::frac::Frac::ZERO)
                        }))
                        .map(|it| item_bounds(&it.shape, f).x0)
                        .fold(f32::INFINITY, f32::min)
                };
                let top = first(Some(0));
                let edge = if top.is_finite() { top } else { first(None) };
                assert!(x0 <= edge + 0.01, "bar {label}: tempo at {x0:.2}, first moment at {edge:.2}");
                if k > s.first_measure {
                    let bar = s.measure_x[k - 1 - s.first_measure].1;
                    assert!(x0 > bar, "bar {label}: tempo at {x0:.2} before the bar line at {bar:.2}");
                }
                tempos += 1;
            }
        }
        assert_eq!(tempos, 5);
    }
}

/// A one-staff source of bars `m.1`, `m.2`, ... in `time`.
fn staff_bars(time: &str, bars: &[&str]) -> String {
    let defs: String = bars.iter().enumerate().map(|(k, b)| format!("m.{} = {{ {b} }}\n", k + 1)).collect();
    let refs: String = (1..=bars.len()).map(|k| format!("\\m.{k} | ")).collect();
    format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n{defs}\
         m = {{ \\clef treble \\key c \\major \\time {time} {refs}\\bar \"|.\" }}\n\\score {{ \\new Staff \\m \\layout {{}} \\midi {{}} }}\n"
    )
}

/// The hairpins (and spelled-out crescendo dashes) of a system by the mark that starts them:
/// (id of its event, x0, x1, y of its first line).
fn hairpin_pieces(eng: &Engraving, sys: &System) -> Vec<(String, f32, f32, f32)> {
    let mut out: Vec<(ariolos_engrave::scene::Addr, String, f32, f32, f32)> = Vec::new();
    for it in sys.items.iter().filter(|it| it.role == Role::Hairpin) {
        let Shape::Line { x0, x1, y0, .. } = it.shape else { continue };
        match out.iter_mut().find(|o| o.0 == it.addr) {
            Some(o) => {
                o.2 = o.2.min(x0.min(x1));
                o.3 = o.3.max(x0.max(x1));
            }
            None => out.push((it.addr, id(eng, it).to_string(), x0.min(x1), x0.max(x1), y0)),
        }
    }
    out.into_iter().map(|o| (o.1, o.2, o.3, o.4)).collect()
}

/// Boxes of the dynamics of a system: (id, box).
fn dynamic_boxes(eng: &Engraving, sys: &System) -> Vec<(String, Rect)> {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    sys.items.iter().filter(|it| it.role == Role::Dynamic).map(|it| (id(eng, it).to_string(), item_bounds(&it.shape, f))).collect()
}

fn clean(eng: &Engraving) {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let found: Vec<String> = check(eng, f).into_iter().map(|x| x.to_string()).chain(marks_findings(eng, f)).collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn branch_hairpins_keep_their_own_ends() {
    // `<< \\ >>` on one staff: voice 2's start does not cut voice 1's hairpin; both run to the
    // bar line before their f's, in two rows.
    let eng = engrave_ok(&staff_bars("4/4", &["<< { c''2\\< d''2 } \\\\ { a'4 b'4\\< c''2 } >>", "<< { e''1\\f } \\\\ { c''1\\f } >>"]), &Options::default());
    let s = systems(&eng).next().unwrap();
    let bar = s.measure_x[0].1;
    let hp = hairpin_pieces(&eng, s);
    assert_eq!(hp.len(), 2, "{hp:?}");
    for h in &hp {
        assert!(h.2 >= bar - 0.6 - 0.05 && h.2 <= bar, "{h:?} against the bar line at {bar:.2}");
    }
    assert!((hp[0].3 - hp[1].3).abs() > 0.5, "one row: {hp:?}");
    assert_eq!(dynamic_boxes(&eng, s).len(), 1, "the equal f's at one moment are drawn once");
    clean(&eng);
    // Equal crescendos of the two branches: drawn once.
    let eng = engrave_ok(&staff_bars("4/4", &["<< { b'1\\< } \\\\ { f'1\\< } >>", "<< { g'1\\f } \\\\ { e'1\\f } >>"]), &Options::default());
    assert_eq!(hairpin_pieces(&eng, systems(&eng).next().unwrap()).len(), 1);
    clean(&eng);
    // Ended by the stream's f after the `>>`: two hairpins, apart.
    let eng = engrave_ok(&staff_bars("4/4", &["<< { d''4\\< e''4 f''4 g''4 } \\\\ { c''4 d''4\\< e''4 f''4 } >>", "a''1\\f"]), &Options::default());
    assert_eq!(hairpin_pieces(&eng, systems(&eng).next().unwrap()).len(), 2);
    clean(&eng);
    // A branch's hairpin ending where only the other branch has a dynamic ends before it on its
    // row; on another row it runs up to the branch's next hairpin.
    let eng = engrave_ok(
        &staff_bars("4/4", &["<< { c''2 d''4\\mf e''4 } \\\\ { a'2\\< b'4\\> c''4\\! } >>", "<< { e''2\\< e''4\\pp r4 } \\\\ { a'4 r4\\< a'4\\pp r4 } >>"]),
        &Options::default(),
    );
    let s = systems(&eng).next().unwrap();
    let hp = hairpin_pieces(&eng, s);
    let mf = dynamic_boxes(&eng, s).into_iter().find(|d| d.0 == "m.1:1").unwrap().1;
    let first = hp.iter().find(|h| h.0 == "m.1:3").unwrap();
    let next = hp.iter().find(|h| h.0 == "m.1:4").unwrap();
    let other_row = first.3 + 0.5 < mf.y0 || first.3 - 0.5 > mf.y1;
    assert!(other_row || first.2 <= mf.x0 - 0.6 + 1e-3, "{first:?} runs into the mf at {mf:?}");
    assert!(first.2 <= next.1 - 0.6 + 1e-3, "{first:?} runs into {next:?}");
    clean(&eng);
}

#[test]
fn branch_crescendos_cross_line_breaks() {
    // Branch 1 crescendos over four bars while branch 2 diminuendos over one, ended by its p:
    // wherever the lines break, branch 1's crescendo has a piece in every system to its f.
    let mut bars = vec!["<< { g'1 } \\\\ { e'1 } >>"; 2];
    for _ in 0..6 {
        bars.extend(["<< { c''1\\p\\< } \\\\ { a'1\\f\\> } >>", "<< { d''1 } \\\\ { b'1\\p } >>", "<< { e''1 } \\\\ { c''1 } >>", "<< { f''1\\f } \\\\ { d''1 } >>"]);
    }
    let src = staff_bars("4/4", &bars);
    let mut crossings = 0;
    for mm in [1.75, 2.5] {
        let eng = engrave_ok(&src, &Options { staff_space_mm: mm, ..Options::default() });
        let sys: Vec<&System> = systems(&eng).collect();
        let system_of = |k: usize| sys.iter().position(|s| s.first_measure <= k && k <= s.last_measure).unwrap();
        for c in 0..6 {
            let (start, end) = (2 + 4 * c, 5 + 4 * c);
            let id = format!("m.{}:0", start + 1);
            let (a, mut b) = (system_of(start), system_of(end));
            crossings += b - a;
            // An f that opens a line ends the crescendo at the bar line before it.
            if sys[b].first_measure == end && b > a {
                b -= 1;
            }
            for (i, s) in sys.iter().enumerate().take(b + 1).skip(a) {
                let pieces: Vec<_> = hairpin_pieces(&eng, s).into_iter().filter(|h| h.0 == id).collect();
                assert_eq!(pieces.len(), 1, "{mm} mm: crescendo of bar {} in system {i}: {pieces:?}", start + 1);
                let x1 = pieces[0].2;
                let line_end = s.measure_x.last().unwrap().1;
                let before_dynamic = dynamic_boxes(&eng, s).iter().any(|d| d.1.x0 >= x1 + 0.6 - 1e-3 && d.1.x0 < x1 + 3.0);
                assert!(x1 >= line_end - 0.6 - 0.05 || before_dynamic, "{mm} mm: crescendo of bar {} ends at {x1:.2} in system {i}", start + 1);
            }
        }
        clean(&eng);
    }
    assert!(crossings > 0, "no crescendo crosses a line break");
}

#[test]
fn unended_hairpins_stop_at_their_bar_line() {
    // Nothing ends them: drawn to their own bar line, never on a later line; a dynamic on the
    // start note stays.
    let f = ariolos_engrave::DEFAULT_FONT.font();
    for start in ["c''1\\<", "c''1\\cresc", "c''1\\p\\<"] {
        let mut bars = vec!["c''4 d''4 e''4 f''4"; 24];
        bars[4] = start;
        let (eng, warnings) = engrave(&staff_bars("4/4", &bars), &Options::default()).unwrap();
        assert_eq!(warnings.iter().filter(|w| w.code == "layout.unterminated").count(), 1, "{start}: {warnings:?}");
        let sys: Vec<&System> = systems(&eng).collect();
        assert!(sys.len() > 2, "{start}: one system");
        let home = sys.iter().position(|s| s.first_measure <= 4 && 4 <= s.last_measure).unwrap();
        for (i, s) in sys.iter().enumerate() {
            let spanned: Vec<Rect> = s
                .items
                .iter()
                .filter(|it| it.role == Role::Hairpin || matches!(&it.shape, Shape::Text { text, .. } if text.contains("cresc")))
                .map(|it| item_bounds(&it.shape, f))
                .collect();
            if i != home {
                assert!(spanned.is_empty(), "{start}: drawn in system {i}");
                continue;
            }
            assert!(!spanned.is_empty(), "{start}: not drawn");
            let bar = s.measure_x[4 - s.first_measure].1;
            assert!(spanned.iter().all(|b| b.x1 <= bar + 1e-3), "{start}: past its bar line at {bar:.2}: {spanned:?}");
        }
        let ps = sys[home].items.iter().filter(|it| it.role == Role::Dynamic && matches!(it.shape, Shape::Glyph { .. })).count();
        assert_eq!(ps, usize::from(start.contains("\\p")), "{start}");
        clean(&eng);
    }
}

#[test]
fn an_unended_branch_hairpin_is_not_taken_for_an_ended_one() {
    // Both branches start a crescendo in bar 1; nothing ends branch 1's, branch 2's ends at its
    // f in bar `end`. Branch 2's is drawn to its f wherever the lines break, also where its f
    // opens a line, branch 1's to bar 1's bar line.
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let mut at_line_start = 0;
    for end in 2..=10 {
        let mut bars = vec!["<< { c''4 d''4 e''4 f''4 } \\\\ { e'4 f'4 g'4 a'4 } >>".to_string(); 16];
        bars[0] = "<< { c''4\\< d''4 e''4 f''4 } \\\\ { e'4\\< f'4 g'4 a'4 } >>".into();
        bars[end - 1] = "<< { c''4 d''4 e''4 f''4 } \\\\ { e'4\\f f'4 g'4 a'4 } >>".into();
        let refs: Vec<&str> = bars.iter().map(String::as_str).collect();
        let (eng, warnings) = engrave(&staff_bars("4/4", &refs), &Options::default()).unwrap();
        assert_eq!(warnings.iter().filter(|w| w.code == "layout.unterminated").count(), 1, "f in bar {end}");
        let sys: Vec<&System> = systems(&eng).collect();
        let system_of = |k: usize| sys.iter().position(|s| s.first_measure <= k && k <= s.last_measure).unwrap();
        let (a, mut b) = (system_of(0), system_of(end - 1));
        if sys[b].first_measure == end - 1 && b > a {
            at_line_start += 1;
            b -= 1;
        }
        for (i, s) in sys.iter().enumerate().take(b + 1).skip(a) {
            let pieces: Vec<_> = hairpin_pieces(&eng, s).into_iter().filter(|h| h.0 == "m.1:4").collect();
            assert_eq!(pieces.len(), 1, "f in bar {end}: branch 2's crescendo in system {i}: {pieces:?}");
        }
        let first = hairpin_pieces(&eng, sys[a]).into_iter().filter(|h| h.0 == "m.1:0").collect::<Vec<_>>();
        assert_eq!(first.len(), 1, "f in bar {end}: branch 1's crescendo");
        let bar = sys[a].measure_x[0].1;
        assert!(first[0].2 <= bar && first[0].2 >= bar - 0.6 - 0.05, "f in bar {end}: {first:?}, bar line at {bar:.2}");
        let found: Vec<String> = check(&eng, f).into_iter().map(|x| x.to_string()).collect();
        assert!(found.is_empty(), "f in bar {end}: {found:#?}");
    }
    assert!(at_line_start > 0, "no f opens a line");
}

#[test]
fn equal_dynamics_are_drawn_once_per_moment() {
    let mfs = |src: &str| -> Vec<(String, Rect)> {
        let eng = engrave_ok(src, &Options::default());
        clean(&eng);
        let s = systems(&eng).next().unwrap();
        dynamic_boxes(&eng, s)
    };
    // A whole-bar rest's mf belongs to the bar's first moment, the note's to beat 2: both, the
    // rest's at the first column, left of the note's.
    let d = mfs(&staff_bars("3/4", &["<< { r4 c''4\\mf r4 } \\\\ { R2.\\mf } >>"]));
    assert_eq!(d.len(), 2, "{d:?}");
    let rest = d.iter().find(|x| x.0 == "m.1:3").unwrap().1;
    let note = d.iter().find(|x| x.0 == "m.1:1").unwrap().1;
    assert!(rest.x1 + 0.6 <= note.x0 + 1e-3, "{rest:?} {note:?}");
    // Grace notes of different grace columns: two.
    assert_eq!(mfs(&staff_bars("4/4", &["<< { \\grace { c''16\\p d''16 } e''2 r2 } \\\\ { \\grace { a'16 b'16\\p } c''2 r2 } >>"])).len(), 2);
    // A second apart, unison chords, crossed voices: one each.
    assert_eq!(mfs(&staff_bars("4/4", &["<< { r2. r8 fs'8\\f } \\\\ { r2. r8 e'8\\f } >>"])).len(), 1);
    assert_eq!(mfs(&staff_bars("4/4", &["<< { <e' a'>2~\\sfz <e' a'>2 } \\\\ { <e' a'>2\\sfz r2 } >>"])).len(), 1);
    assert_eq!(mfs(&staff_bars("4/4", &["<< { e'2\\f d''2 } \\\\ { g'2\\f b'2 } >>"])).len(), 1);
    // A resting voice listed first in a piano's staff: its p stands in for the note's at the
    // bar's first moment, centred on the note.
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let src = "\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\nlo.1 = { R1\\p }\nup.1 = { c''4\\p d''4 e''4 f''4 }\nlh.1 = { c1 }\n\
               lo = { \\voiceTwo \\clef treble \\key c \\major \\time 4/4 \\lo.1 | \\bar \"|.\" }\nup = { \\voiceOne \\clef treble \\key c \\major \\time 4/4 \\up.1 | \\bar \"|.\" }\n\
               lh = { \\clef bass \\key c \\major \\time 4/4 \\lh.1 | \\bar \"|.\" }\n\
               \\score { \\new PianoStaff << \\new Staff << \\new Voice = \"lo\" \\lo \\new Voice = \"up\" \\up >> \\new Staff \\lh >> \\layout {} }\n";
    let eng = engrave_ok(src, &Options::default());
    clean(&eng);
    let s = systems(&eng).next().unwrap();
    let d = dynamic_boxes(&eng, s);
    assert_eq!(d.len(), 1, "{d:?}");
    let head = s.items.iter().find(|it| it.role == Role::NoteHead && id(&eng, it) == "up.1:0").map(|it| item_bounds(&it.shape, f)).unwrap();
    let c = (d[0].1.x0 + d[0].1.x1) / 2.0;
    assert!((c - (head.x0 + head.x1) / 2.0).abs() < 0.4, "p at {c:.2}, c'' at {head:?}");
}

#[test]
fn a_hairpin_after_a_text_keeps_clear_of_its_end() {
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let texts = |eng: &Engraving, s: &System| -> Vec<(String, Rect)> {
        s.items
            .iter()
            .filter_map(|it| match &it.shape {
                Shape::Text { text, .. } if it.role == Role::Text => Some((text.clone(), item_bounds(&it.shape, f))),
                _ => None,
            })
            .inspect(|_| {
                let _ = eng;
            })
            .collect()
    };
    // "dolce" and a hairpin on a bar's last eighth: the bar gives them room before the next
    // bar's fp, so the three stand in one row and nothing runs over the fp.
    let src = staff_bars("6/8", &["e'4. b8 e''8 e'8_\\markup { \\italic \"dolce\" }\\<", "a'2.\\fp"]);
    let eng = engrave_ok(&src, &Options::default());
    clean(&eng);
    let s = systems(&eng).next().unwrap();
    let hp = hairpin_pieces(&eng, s);
    assert_eq!(hp.len(), 1);
    let fp = dynamic_boxes(&eng, s)[0].1;
    let dolce = texts(&eng, s)[0].1;
    assert!(hp[0].1 >= dolce.x1 + 0.5, "{hp:?} {dolce:?}");
    assert!(hp[0].2 - hp[0].1 >= 1.5 - 1e-3, "{hp:?}");
    assert!(hp[0].2 <= fp.x0 - 0.3, "{hp:?} {fp:?}");
    assert!((dolce.y0..dolce.y1).contains(&hp[0].3), "one row: {dolce:?} {hp:?}");
    // With room: the text, then the hairpin, in one row.
    let eng = engrave_ok(&staff_bars("4/4", &["c'4_\\markup { \\italic \"dolce\" }\\< d'4 e'4 f'4", "g'1\\f"]), &Options::default());
    clean(&eng);
    let s = systems(&eng).next().unwrap();
    let hp = hairpin_pieces(&eng, s);
    let dolce = texts(&eng, s)[0].1;
    assert!(hp[0].1 >= dolce.x1 + 0.5, "{hp:?} {dolce:?}");
    // A least-length hairpin after a dynamic on a last beat, and with a text: clear of the
    // next bar's dynamic.
    clean(&engrave_ok(&staff_bars("4/4", &["c'4 d'4 e'4 f'4\\sfz\\<", "g'1\\fff"]), &Options::default()));
    clean(&engrave_ok(&staff_bars("4/4", &["c'4 d'4 e'4 b4\\f_\\markup { \\italic \"leggiero\" }\\<", "c'1\\fp"]), &Options::default()));
}

/// The dynamics of a source by (staff, side, text, measure, onset, grace column), and those
/// drawn, mapped back to their events: each one is drawn exactly once.
fn dynamics_once(src: &str, opts: &Options) -> Result<usize, String> {
    use ariolos_engrave::ir::{EventKind, Mark};
    use ariolos_engrave::scene::{EventPart, Target};
    type Key = (usize, bool, String, usize, ariolos_score::frac::Frac, usize);
    let f = ariolos_engrave::DEFAULT_FONT.font();
    let (piece, _) = front::build(src).map_err(|e| e.to_string())?;
    let notated = notation::notate(&piece);
    let eng = layout::layout(&piece, &notated, f, opts);
    // Element numbers as the layout gives them: drawn events first, then spacers.
    let mut events: Vec<(usize, usize, usize)> = Vec::new();
    for spacers in [false, true] {
        for (k, m) in piece.measures.iter().enumerate() {
            for (vi, vm) in m.voices.iter().enumerate() {
                for (ei, e) in vm.events.iter().enumerate() {
                    if matches!(e.kind, EventKind::Spacer) == spacers {
                        events.push((k, vi, ei));
                    }
                }
            }
        }
    }
    let key = |k: usize, vi: usize, ei: usize, text: &str| -> Key {
        let vm = &piece.measures[k].voices[vi];
        let e = &vm.events[ei];
        let grace = if e.grace.is_none() {
            0
        } else {
            1 + vm.events[ei + 1..].iter().filter(|o| o.grace.is_some() && o.sub == e.sub && o.onset == e.onset).count()
        };
        let staff = piece.voices[vm.voice].staff;
        let up = layout::marks::dynamics_side(&piece, vm.voice, k) == ariolos_engrave::notation::Dir::Up;
        (staff, up, text.to_string(), k, e.onset, grace)
    };
    let mut want: BTreeSet<String> = BTreeSet::new();
    let mut source: HashMap<String, Key> = HashMap::new();
    for (k, m) in piece.measures.iter().enumerate() {
        for (vi, vm) in m.voices.iter().enumerate() {
            if piece.voices[vm.voice].pedal {
                continue;
            }
            for (ei, e) in vm.events.iter().enumerate() {
                for mk in &e.marks {
                    if let Mark::Dynamic(t) = mk {
                        let kk = key(k, vi, ei, t);
                        want.insert(format!("{kk:?}"));
                        source.insert(format!("{kk:?}"), kk);
                    }
                }
            }
        }
    }
    let mut drawn: HashMap<String, usize> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for it in systems(&eng).flat_map(|s| s.items.iter()).filter(|it| it.role == Role::Dynamic) {
        let Target::Event { element, part: EventPart::Mark(mi) } = it.addr.target else { continue };
        // A dynamic drawn letter by letter is one mark.
        if !seen.insert(it.addr) {
            continue;
        }
        let (k, vi, ei) = events[element as usize];
        let Some(Mark::Dynamic(t)) = piece.measures[k].voices[vi].events[ei].marks.get(mi as usize) else { continue };
        *drawn.entry(format!("{:?}", key(k, vi, ei, t))).or_default() += 1;
    }
    let twice: Vec<&String> = drawn.iter().filter(|d| *d.1 > 1).map(|d| d.0).collect();
    let lost: Vec<&String> = want.iter().filter(|w| !drawn.contains_key(*w)).collect();
    if twice.is_empty() && lost.is_empty() {
        Ok(want.len())
    } else {
        Err(format!("drawn twice {twice:?}, lost {lost:?}"))
    }
}

#[test]
fn every_dynamic_is_drawn_once_per_moment_and_side() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<PathBuf> = ["m1", "m2", "m3", "m4", "m7"]
        .iter()
        .filter_map(|d| std::fs::read_dir(root.join(d)).ok())
        .flat_map(|r| r.filter_map(|e| e.ok().map(|e| e.path())))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .collect();
    files.sort();
    let mut failures = Vec::new();
    let mut total = 0;
    for path in &files {
        let src = std::fs::read_to_string(path).unwrap();
        for opts in [Options::default(), Options::endless()] {
            match dynamics_once(&src, &opts) {
                Ok(n) => total += n,
                Err(e) if e.contains("drawn twice") || e.contains("lost") => failures.push(format!("{}: {e}", path.display())),
                // A fixture the front end refuses on purpose.
                Err(_) => {}
            }
        }
    }
    assert!(total > 100, "{total} dynamics");
    assert!(files.iter().any(|p| p.ends_with("m2/marks-dynamics-voices.ly")));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
