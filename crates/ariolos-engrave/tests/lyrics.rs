//! Lyrics (`layout/lyrics.rs`, the front end's `\lyricsto` matching): every lyrics fixture in
//! `tests/fixtures/m3/` engraves and passes the scene checks in both views, plus the lyric
//! rules as numeric invariants on the scene: one baseline per verse and system at least 5.5 sp
//! below the middle line and clear of the notes, verses 2.8 apart, syllables in order with
//! LilyPond's word gap and room for every hyphen, hyphens between their syllables, extenders on
//! the baseline under melismas only, words clear of the next staff, dynamics above a staff with
//! lyrics, and spacing that widens for words without letting a longer note get less space.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::Font;
use ariolos_engrave::ir::Piece;
use ariolos_engrave::layout::lyrics::{self, BASELINE, HYPHEN_GAP, LYRIC_SIZE, NEXT_STAFF_PAD, VERSE_DISTANCE, WORD_GAP};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{Engraving, Item, Rect, Role, Shape, SyllablePart, System, Target};
use ariolos_engrave::{front, notation};

const EPS: f32 = 0.02;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m3")
}

fn lyrics_fixtures() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(fixture_dir())
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly") && p.file_name().unwrap().to_string_lossy().starts_with("lyrics-"))
        .collect();
    out.sort();
    out
}

fn font() -> &'static Font {
    ariolos_engrave::DEFAULT_FONT.font()
}

fn build(src: &str) -> Piece {
    front::build(src).unwrap_or_else(|e| panic!("refused: {e}")).0
}

fn engrave(piece: &Piece, opts: &Options) -> Engraving {
    layout::layout(piece, &notation::notate(piece), font(), opts)
}

fn systems(eng: &Engraving) -> impl Iterator<Item = &System> {
    eng.pages.iter().flat_map(|p| p.systems.iter())
}

/// A syllable as drawn: text, box, baseline, note.
struct Drawn {
    text: String,
    b: Rect,
    base: f32,
    element: Option<u32>,
}

/// Syllables of one staff of a system grouped by baseline (one group per verse), from the
/// staff down, each in x order.
fn verses(sys: &System, staff: usize) -> Vec<(f32, Vec<Drawn>)> {
    let mut by_base: BTreeMap<i64, Vec<Drawn>> = BTreeMap::new();
    for it in sys.items.iter().filter(|it| it.role == Role::Lyric && it.staff == Some(staff as u16)) {
        if let Shape::Text { text, y, .. } = &it.shape {
            let d = Drawn { text: text.clone(), b: item_bounds(&it.shape, font()), base: *y, element: it.element };
            by_base.entry((y * 1000.0).round() as i64).or_default().push(d);
        }
    }
    by_base
        .into_values()
        .map(|mut v| {
            v.sort_by(|a, b| a.b.x0.total_cmp(&b.b.x0));
            (v[0].base, v)
        })
        .collect()
}

/// Hyphens and extenders of one staff: (x0, x1, y, width).
fn lines(sys: &System, staff: usize) -> Vec<(f32, f32, f32, f32)> {
    sys.items
        .iter()
        .filter(|it| it.role == Role::Lyric && it.staff == Some(staff as u16))
        .filter_map(|it| match it.shape {
            Shape::Line { x0, x1, y0, width, .. } => Some((x0, x1, y0, width)),
            _ => None,
        })
        .collect()
}

fn is_note_ink(it: &Item) -> bool {
    matches!(
        it.role,
        Role::NoteHead | Role::Stem | Role::Beam | Role::Accidental | Role::Dot | Role::Flag | Role::LedgerLine | Role::Rest | Role::Tie | Role::Slur
    )
}

/// The lyric rules on one engraving; one message per violation.
fn lyric_findings(piece: &Piece, eng: &Engraving) -> Vec<String> {
    let mut out = Vec::new();
    let f = font();
    let x_height = 0.45 * LYRIC_SIZE;
    for (sno, sys) in systems(eng).enumerate() {
        for (staff, &top) in sys.staff_tops.iter().enumerate() {
            let vs = verses(sys, staff);
            if vs.is_empty() {
                continue;
            }
            let mid = top + 2.0;
            // First verse: at least 5.5 below the middle line; verses 2.8 apart.
            if vs[0].0 < top + BASELINE - EPS {
                out.push(format!("system {sno} staff {staff}: first baseline {:.2} below the middle line", vs[0].0 - mid));
            }
            for w in vs.windows(2) {
                if (w[1].0 - w[0].0) < VERSE_DISTANCE - EPS {
                    out.push(format!("system {sno}: verses {:.2} apart", w[1].0 - w[0].0));
                }
            }
            if vs.len() > piece.lyrics.iter().filter(|l| l.staff == staff).count() {
                out.push(format!("system {sno} staff {staff}: {} baselines for fewer verses", vs.len()));
            }
            let notes: Vec<Rect> = sys
                .items
                .iter()
                .filter(|it| it.staff == Some(staff as u16) && is_note_ink(it))
                .map(|it| item_bounds(&it.shape, f))
                .collect();
            let line_end = sys
                .items
                .iter()
                .filter(|it| it.role == Role::StaffLine && it.staff == Some(staff as u16))
                .map(|it| item_bounds(&it.shape, f).x1)
                .fold(f32::NEG_INFINITY, f32::max);
            for (base, syls) in &vs {
                if let Some(last) = syls.last() {
                    if last.b.x1 > line_end + EPS {
                        out.push(format!("system {sno}: \"{}\" ends {:.2} beyond the staff", last.text, last.b.x1 - line_end));
                    }
                }
                for s in syls {
                    // Clear of the notes by at least the x-height and the padding (letters are
                    // placed by their own heights; boxes of ink are coarser, so this is lenient).
                    for n in notes.iter().filter(|n| n.x0 < s.b.x1 - 0.3 && n.x1 > s.b.x0 + 0.3) {
                        if n.y1 > base - x_height - 0.5 + EPS + 0.6 {
                            out.push(format!("system {sno}: \"{}\" at {base:.2} under ink reaching {:.2}", s.text, n.y1));
                        }
                    }
                }
                // In order, apart by a word gap at least.
                for w in syls.windows(2) {
                    let gap = w[1].b.x0 - w[0].b.x1;
                    if gap < WORD_GAP - EPS {
                        out.push(format!("system {sno}: \"{}\" and \"{}\" {gap:.2} apart", w[0].text, w[1].text));
                    }
                }
            }
            // Hyphens and extenders: on a verse's baseline, outside the syllables.
            for (x0, x1, y, width) in lines(sys, staff) {
                let Some((base, syls)) = vs.iter().find(|(b, _)| (y - (b - lyrics::hyphen().rise)).abs() < 1e-3 || (y - (b - width / 2.0)).abs() < 1e-3)
                else {
                    out.push(format!("system {sno}: lyric line at {y:.2} on no baseline"));
                    continue;
                };
                if x1 - x0 < 0.29 {
                    out.push(format!("system {sno}: lyric line only {:.2} long", x1 - x0));
                }
                if let Some(s) = syls.iter().find(|s| s.b.x0 < x1 - EPS && s.b.x1 > x0 + EPS) {
                    out.push(format!("system {sno}: lyric line {x0:.2}..{x1:.2} at {base:.2} runs through \"{}\"", s.text));
                }
            }
        }
        // Words keep their padding to the next staff down.
        for staff in 0..sys.staff_tops.len().saturating_sub(1) {
            let words: Vec<Rect> = sys
                .items
                .iter()
                .filter(|it| it.role == Role::Lyric && it.staff == Some(staff as u16))
                .map(|it| item_bounds(&it.shape, f))
                .collect();
            let next_top = sys.staff_tops[staff + 1];
            let below: Vec<Rect> = sys.items.iter().filter(|it| it.staff == Some(staff as u16 + 1)).map(|it| item_bounds(&it.shape, f)).collect();
            for w in &words {
                for b in below.iter().filter(|b| b.x0 < w.x1 && b.x1 > w.x0) {
                    if b.y0 - w.y1 < NEXT_STAFF_PAD - 0.2 && b.y0 < next_top + 4.0 {
                        out.push(format!("system {sno}: words of staff {staff} {:.2} above the next staff's ink", b.y0 - w.y1));
                    }
                }
            }
        }
        // Dynamics above every staff with lyrics.
        for it in sys.items.iter().filter(|it| it.role == Role::Dynamic) {
            let Some(s) = it.staff else { continue };
            if piece.lyrics.iter().any(|l| l.staff == s as usize) {
                let b = item_bounds(&it.shape, f);
                if b.y1 > sys.staff_tops[s as usize] + 0.5 {
                    out.push(format!("system {sno}: a dynamic of staff {s} below the staff top ({:.2})", b.y1));
                }
            }
        }
    }
    out
}

fn findings_of(files: &[PathBuf]) -> Vec<String> {
    let mut failures = Vec::new();
    for path in files {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let piece = build(&std::fs::read_to_string(path).unwrap());
        assert!(!piece.lyrics.is_empty(), "{name}: no lyrics");
        for opts in [Options::default(), Options::endless()] {
            let eng = engrave(&piece, &opts);
            let endless = opts.view == layout::View::Endless;
            failures.extend(check(&eng, font()).into_iter().map(|x| format!("{name} (endless {endless}): {x}")));
            failures.extend(lyric_findings(&piece, &eng).into_iter().map(|x| format!("{name} (endless {endless}): {x}")));
        }
    }
    failures
}

#[test]
fn every_lyrics_fixture_engraves_and_keeps_the_rules() {
    let files = lyrics_fixtures();
    assert!(files.len() >= 5, "fixtures missing: {files:?}");
    let failures = findings_of(&files);
    assert!(failures.is_empty(), "{} findings:\n{}", failures.len(), failures.join("\n"));
}

fn fixture(name: &str) -> (Piece, Engraving) {
    let piece = build(&std::fs::read_to_string(fixture_dir().join(format!("{name}.ly"))).unwrap());
    let eng = engrave(&piece, &Options::default());
    (piece, eng)
}

#[test]
fn every_syllable_is_drawn_once() {
    for path in lyrics_fixtures() {
        let piece = build(&std::fs::read_to_string(&path).unwrap());
        for opts in [Options::default(), Options::endless()] {
            let eng = engrave(&piece, &opts);
            // Words sharing a note are separate text runs with one syllable address. Every
            // word still appears once, attached to its own source syllable.
            let want: BTreeMap<_, Vec<String>> = piece.lyrics.iter().enumerate().flat_map(|(l, line)| {
                line.syllables.iter().enumerate().map(move |(i, s)| {
                    ((l as u16, i as u32), s.text.split_whitespace().map(str::to_string).collect())
                })
            }).collect();
            let mut got: BTreeMap<_, Vec<String>> = BTreeMap::new();
            for it in systems(&eng).flat_map(|s| &s.items) {
                if let (Target::Syllable { line, syllable, part: SyllablePart::Text }, Shape::Text { text, .. }) = (it.addr.target, &it.shape) {
                    got.entry((line, syllable)).or_default().push(text.clone());
                }
            }
            assert_eq!(got, want, "{}", path.display());
        }
    }
}

#[test]
fn hyphens_never_drop_and_extenders_mark_melismas_only() {
    // LilyPond drops the hyphens of "Twin-kle" and "won-der" (its 0.1 sp hyphen room) and draws
    // a 1.5 sp stub after "star," sung to one note.
    let (piece, eng) = fixture("lyrics-hyphens");
    let hyphens: usize = piece.lyrics.iter().flat_map(|l| &l.syllables).filter(|s| s.hyphen).count();
    let (mut drawn_h, mut drawn_e) = (0, 0);
    for sys in systems(&eng) {
        let vs = verses(sys, 0);
        for (x0, x1, y, w) in lines(sys, 0) {
            let base = vs.iter().map(|v| v.0).find(|b| (y - (b - lyrics::hyphen().rise)).abs() < 1e-3);
            match base {
                Some(_) => drawn_h += 1,
                None => {
                    drawn_e += 1;
                    assert!(x1 - x0 >= lyrics::EXTENDER_DRAWN, "extender {x0}..{x1}");
                    assert!((w - font().defaults().lyric_line_thickness).abs() < 1e-4);
                }
            }
        }
    }
    assert_eq!(drawn_h, hyphens, "every hyphen drawn");
    // "are! __" over a tie and "sky, __ _ _"; not "star, __" on one note.
    assert_eq!(drawn_e, 2);
    let star = piece.lyrics[0].syllables.iter().find(|s| s.text == "star,").unwrap();
    assert!(star.extender && !star.melisma());
}

#[test]
fn melismas_start_at_their_note_and_others_centre() {
    let (piece, eng) = fixture("lyrics-melisma");
    let heads: Vec<(String, Rect)> = systems(&eng)
        .flat_map(|s| s.items.iter())
        .filter(|it| it.role == Role::NoteHead)
        .map(|it| (eng.elements[it.element.unwrap() as usize].id.clone(), item_bounds(&it.shape, font())))
        .collect();
    let mut checked = 0;
    for sys in systems(&eng) {
        for it in sys.items.iter().filter(|it| it.role == Role::Lyric) {
            let Shape::Text { text, .. } = &it.shape else { continue };
            let b = item_bounds(&it.shape, font());
            let id = &eng.elements[it.element.unwrap() as usize].id;
            let h = heads.iter().find(|(i, _)| i == id).unwrap().1;
            let syl = piece.lyrics[0].syllables.iter().find(|s| &s.text == text).unwrap();
            if syl.melisma() {
                assert!((b.x0 - h.x0).abs() < 1e-3, "{text} starts at {} not {}", b.x0, h.x0);
            } else {
                assert!(((b.x0 + b.x1) / 2.0 - (h.x0 + h.x1) / 2.0).abs() < 1e-3, "{text} not centred");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, piece.lyrics[0].syllables.len());
}

#[test]
fn two_verses_stack_under_one_staff() {
    let (piece, eng) = fixture("lyrics-verses");
    assert_eq!(piece.lyrics.len(), 2);
    for sys in systems(&eng) {
        let vs = verses(sys, 0);
        assert_eq!(vs.len(), 2, "two baselines per system");
        assert!((vs[1].0 - vs[0].0 - VERSE_DISTANCE).abs() < 1e-3);
        // The verses are sung to the same notes.
        let notes = |v: &Vec<Drawn>| v.iter().map(|d| d.element).collect::<Vec<_>>();
        assert_eq!(notes(&vs[0].1), notes(&vs[1].1));
    }
}

/// Column x of each event of a measure in the endless view, by element id.
fn head_x(eng: &Engraving) -> BTreeMap<String, f32> {
    let mut out = BTreeMap::new();
    for it in systems(eng).flat_map(|s| s.items.iter()).filter(|it| it.role == Role::NoteHead) {
        let id = eng.elements[it.element.unwrap() as usize].id.clone();
        out.entry(id).or_insert(item_bounds(&it.shape, font()).x0);
    }
    out
}

#[test]
fn words_widen_the_spacing_and_longer_notes_keep_more_room() {
    let src = std::fs::read_to_string(fixture_dir().join("lyrics-long-words.ly")).unwrap();
    let with = build(&src);
    let without = build(&src.lines().filter(|l| !l.contains("new Lyrics")).collect::<Vec<_>>().join("\n"));
    assert!(without.lyrics.is_empty());
    let a = head_x(&engrave(&with, &Options::endless()));
    let b = head_x(&engrave(&without, &Options::endless()));
    let gap = |m: &BTreeMap<String, f32>, i: &str, j: &str| m[j] - m[i];
    // Bar 2: c''16 c''16 d''16 d''16 e''8 e''8 d''4 r4 with a word on every note: the
    // sixteenths widen, and the eighths and the quarter after them stay about as wide as the
    // widest sixteenth (LilyPond leaves the eighths at their own space, far narrower).
    let sixteenths = ["mel.2:0", "mel.2:1", "mel.2:2", "mel.2:3", "mel.2:4"];
    let widest = sixteenths.windows(2).map(|w| gap(&a, w[0], w[1])).fold(0.0f32, f32::max);
    let tol = lyrics::INVERSION_TOLERANCE;
    assert!(widest > gap(&b, "mel.2:0", "mel.2:1") + 1.0, "words widen the sixteenths");
    assert!(gap(&a, "mel.2:4", "mel.2:5") >= widest - tol - EPS, "an eighth far narrower than a sixteenth");
    assert!(gap(&a, "mel.2:4", "mel.2:5") > gap(&b, "mel.2:4", "mel.2:5") + 1.0, "the eighths keep no room");
    assert!(gap(&a, "mel.2:5", "mel.2:6") >= gap(&a, "mel.2:4", "mel.2:5") - tol - EPS);
}

#[test]
fn rods_reach_across_the_bar_line() {
    // "bright" on the last eighth of bar 1 and "won't you" on the first sixteenth of bar 2.
    let src = std::fs::read_to_string(fixture_dir().join("lyrics-long-words.ly")).unwrap();
    let piece = build(&src);
    let notated = notation::notate(&piece);
    let cols = layout::columns::measure_columns(&piece, 0, &notated.measures[0], font());
    let rods = lyrics::rods(&piece, 0, &cols, font());
    let end = cols.columns.len();
    assert!(rods.iter().any(|r| r.1 == end && r.0 == end - 1), "{rods:?}");
    // The hyphen gap of "Strength -- ened" is the larger one.
    let first = rods.iter().find(|r| r.0 == 0 && r.1 == 1).unwrap();
    let w = |t: &str| lyrics::text_width(t);
    assert!(first.2 >= (w("Strength") + w("ened")) / 2.0 + HYPHEN_GAP - 0.5, "{first:?}");
}

#[test]
fn a_word_broken_across_systems_keeps_its_hyphen_on_the_first() {
    // Forty bars of "la -- la" across every bar line, so words break at every system end.
    let bars: String = (1..=40).map(|k| format!("mel.{k} = {{ e'4 f'4 g'4 a'4 }}\n")).collect();
    let refs: String = (1..=40).map(|k| format!("\\mel.{k} | ")).collect();
    let words = vec!["bro -- ken la la --"; 40].join(" ");
    let src = format!(
        "\\version \"2.26.0\"\n\\language \"english\"\n\\header {{ tagline = ##f }}\n{bars}verseOne = \\lyricmode {{ {words} }}\nmelody = {{ \\clef treble \\key c \\major \\time 4/4 {refs}\\bar \"|.\" }}\n\\score {{ << \\new Staff \\with {{ midiInstrument = \"choir aahs\" }} << \\new Voice = \"melody\" \\melody >> \\new Lyrics \\lyricsto \"melody\" \\verseOne >> \\layout {{}} \\midi {{}} }}\n"
    );
    let piece = build(&src);
    let eng = engrave(&piece, &Options::default());
    let all: Vec<&System> = systems(&eng).collect();
    assert!(all.len() > 2);
    for (k, sys) in all.iter().enumerate() {
        let vs = verses(sys, 0);
        let (first, last) = (&vs[0].1[0], vs[0].1.last().unwrap());
        let hy = lines(sys, 0);
        if k + 1 < all.len() {
            // The last syllable ("la", hyphenated) has its hyphen after it.
            assert!(hy.iter().any(|h| h.0 > last.b.x1 - EPS), "system {k}: no hyphen at the end");
        }
        // No hyphen before the first syllable.
        assert!(hy.iter().all(|h| h.0 > first.b.x0), "system {k}: hyphen before the first syllable");
    }
}
