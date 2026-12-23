//! Both music fonts behind the same SMuFL interface: Bravura (a SMuFL font) and Emmentaler
//! (LilyPond's font, mapped to SMuFL by glyph name in `fonts/emmentaler/emmentaler-20.json`).
//!
//! Every glyph the engraver knows must resolve in both (Emmentaler: itself, or one of the
//! listed fallback glyphs drawn from Bravura); boxes and anchors must agree with the outlines;
//! and every fixture in `fixtures/m1` must engrave with Emmentaler and pass the scene checks.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ariolos_engrave::checks::check;
use ariolos_engrave::font::{bravura, emmentaler, path_bounds, Anchor, Font, MusicFont};
use ariolos_engrave::layout::{self, Options};
use ariolos_engrave::scene::{PathCmd, Shape};
use ariolos_engrave::smufl::{self, *};
use ariolos_engrave::{front, notation};

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

/// Emmentaler lacks these; they are drawn from Bravura. Tuplet numbers are italic text in
/// LilyPond, not Emmentaler glyphs, Emmentaler has no X breve, its circled cross is black only,
/// and its triangle and diamond heads are turned and slanted (not SMuFL's upright ones).
const EMMENTALER_FALLBACK: &[u32] = &[
    NOTEHEAD_X_DOUBLE_WHOLE,
    NOTEHEAD_CIRCLE_X_WHOLE,
    NOTEHEAD_CIRCLE_X_HALF,
    NOTEHEAD_TRIANGLE_UP_WHOLE,
    NOTEHEAD_TRIANGLE_UP_HALF,
    NOTEHEAD_TRIANGLE_UP_BLACK,
    NOTEHEAD_DIAMOND_WHOLE,
    NOTEHEAD_DIAMOND_HALF,
    NOTEHEAD_DIAMOND_BLACK,
    TUPLET_0,
    TUPLET_1,
    TUPLET_2,
    TUPLET_3,
    TUPLET_4,
    TUPLET_5,
    TUPLET_6,
    TUPLET_7,
    TUPLET_8,
    TUPLET_9,
    TUPLET_COLON,
];

#[test]
fn every_glyph_resolves_in_both_fonts() {
    for choice in MusicFont::ALL {
        let f = choice.font();
        for &(name, code) in GLYPHS {
            assert!(f.has_glyph(code), "{}: {name} missing", choice.name());
            assert!(!f.outline(code).is_empty(), "{}: {name} has no outline", choice.name());
            assert!(f.bbox(code).is_some(), "{}: {name} has no box", choice.name());
            // Emmentaler's lyric ties have zero advance and straddle their origin. Lyrics
            // place them by their positive ink width, as braces are placed by their box.
            let no_advance = code == BRACE || (choice == MusicFont::Emmentaler && matches!(code, LYRICS_ELISION | LYRICS_ELISION_NARROW));
            assert!(f.advance(code) > 0.0 || no_advance, "{}: {name} has no advance", choice.name());
            if matches!(code, LYRICS_ELISION | LYRICS_ELISION_NARROW) {
                let b = f.bbox(code).unwrap();
                assert!(b.x1 > b.x0 && b.y0 >= 0.0, "{name}: a visible connector at or below the lyric baseline (y down)");
            }
        }
    }
    let e = emmentaler();
    let fallback: BTreeSet<u32> = GLYPHS.iter().map(|g| g.1).filter(|&c| e.is_fallback(c)).collect();
    let expected: BTreeSet<u32> = EMMENTALER_FALLBACK.iter().copied().collect();
    assert_eq!(fallback, expected, "glyphs drawn from Bravura");
    assert_eq!(e.fallback_glyphs().iter().copied().collect::<BTreeSet<_>>(), expected);
    assert!(bravura().fallback_glyphs().is_empty() && bravura().fallback().is_none());
    // A fallback glyph is Bravura's, box and outline.
    assert_eq!(e.bbox(TUPLET_3), bravura().bbox(TUPLET_3));
    assert_eq!(e.outline(TUPLET_3), bravura().outline(TUPLET_3));
    // Everything else is Emmentaler's own glyph, found by name.
    for &(name, code) in GLYPHS {
        if !e.is_fallback(code) {
            assert!(
                !e.glyph_names(code).is_empty() || e.outline(code).iter().all(|c| !matches!(c, PathCmd::Cubic(..))),
                "{name}: neither an Emmentaler glyph nor a drawn shape"
            );
        }
    }
}

#[test]
fn emmentaler_glyphs_are_found_by_name() {
    let e = emmentaler();
    let names = |code| e.glyph_names(code);
    assert_eq!(names(NOTEHEAD_BLACK), ["noteheads.s2"]);
    assert_eq!(names(NOTEHEAD_HALF), ["noteheads.s1"]);
    assert_eq!(names(G_CLEF), ["clefs.G"]);
    assert_eq!(names(F_CLEF_CHANGE), ["clefs.F_change"]);
    assert_eq!(names(ACCIDENTAL_SHARP), ["accidentals.sharp"]);
    assert_eq!(names(ACCIDENTAL_DOUBLE_FLAT), ["accidentals.flatflat"]);
    assert_eq!(names(FLAG_8TH_UP), ["flags.u3"]);
    assert_eq!(names(FLAG_128TH_DOWN), ["flags.d7"]);
    assert_eq!(names(REST_QUARTER), ["rests.2"]);
    assert_eq!(names(REST_WHOLE_LEGER_LINE), ["rests.0o"]);
    assert_eq!(names(time_sig_digit(4).unwrap()), ["four"]);
    assert_eq!(names(TIME_SIG_COMMON), ["timesig.C44"]);
    assert_eq!(names(ARTIC_STACCATO_ABOVE), ["scripts.staccato"]);
    assert_eq!(names(ARTIC_MARCATO_BELOW), ["scripts.dmarcato"]);
    assert_eq!(names(FERMATA_ABOVE), ["scripts.ufermata"]);
    assert_eq!(names(DYNAMIC_FORTE), ["f"]);
    assert_eq!(names(DYNAMIC_MF), ["m", "f"]);
    assert_eq!(names(DYNAMIC_SFORZATO), ["s", "f", "z"]);
    assert_eq!(names(KEYBOARD_PEDAL_PED), ["pedal.Ped", "pedal.."]);
    assert_eq!(names(KEYBOARD_PEDAL_UP), ["pedal.*"]);
    assert_eq!(names(ORNAMENT_SHORT_TRILL), ["scripts.prall"]);
    assert_eq!(names(BRACKET_TOP), ["brackettips.up"]);
    assert_eq!(names(G_CLEF_8VB), ["clefs.G"], "the 8 is Bravura's clef8");
    assert!(names(TREMOLO_3).is_empty(), "tremolo strokes are drawn");
}

/// The boxes in the metadata are the boxes of the outlines (y down), for every glyph and brace
/// size; this also checks the parts' offsets and the y flip.
#[test]
fn emmentaler_boxes_fit_the_outlines() {
    let e = emmentaler();
    let codes = GLYPHS.iter().map(|g| g.1).chain(e.brace_sizes().iter().map(|b| b.1));
    for code in codes {
        let name = smufl::name_of(code).map_or(format!("U+{code:05X}"), str::to_string);
        let meta = e.metadata_bbox(code).unwrap_or_else(|| panic!("{name}: no box"));
        let got = path_bounds(&e.outline(code)).unwrap();
        for (what, a, b) in [("left", got.x0, meta.x0), ("top", got.y0, meta.y0), ("right", got.x1, meta.x1), ("bottom", got.y1, meta.y1)] {
            assert!(close(a, b, 0.02), "{name}: outline {what} {a} vs metadata {b}");
        }
    }
}

#[test]
fn noteheads_are_a_staff_space_high_with_stems_on_their_edges() {
    for f in [bravura(), emmentaler()] {
        for head in [NOTEHEAD_BLACK, NOTEHEAD_HALF, NOTEHEAD_X_BLACK, NOTEHEAD_X_HALF] {
            let b = f.bbox(head).unwrap();
            let h = b.y1 - b.y0;
            assert!((0.95..=1.2).contains(&h), "{f:?} U+{head:04X}: height {h}");
            assert!(close(b.y0, -b.y1, 0.01), "{f:?} U+{head:04X}: centred on its line");
            assert_eq!(b.x0, 0.0);
            let (ux, uy) = f.anchor(head, Anchor::StemUpSE).unwrap();
            let (dx, dy) = f.anchor(head, Anchor::StemDownNW).unwrap();
            // Up stems leave the right edge above the centre, down stems the left edge below.
            assert!(close(ux, b.x1, 0.005) && uy < 0.0 && uy > b.y0, "{f:?} U+{head:04X} up ({ux}, {uy})");
            assert!(close(dx, b.x0, 0.005) && dy > 0.0 && dy < b.y1, "{f:?} U+{head:04X} down ({dx}, {dy})");
        }
    }
    // Emmentaler's black head: 1.304 sp wide, 1.088 sp high (it covers the staff lines), stems
    // at 0.183 sp from the centre (LilyPond draws them at 0.186).
    let e = emmentaler();
    let b = e.bbox(NOTEHEAD_BLACK).unwrap();
    assert!(close(b.x1, 1.304, 1e-3) && close(b.y1 - b.y0, 1.088, 1e-3), "{b:?}");
    let (_, y) = e.anchor(NOTEHEAD_BLACK, Anchor::StemUpSE).unwrap();
    assert!(close(y, -0.183, 0.005), "{y}");
    // The breve's bars stick out to the left of the head proper (LilyPond lines up the origin).
    assert_eq!(e.anchor(NOTEHEAD_DOUBLE_WHOLE, Anchor::NoteheadOrigin), Some((0.2, 0.0)));
}

#[test]
fn emmentaler_registration_follows_smufl() {
    let e = emmentaler();
    // Time signature digits are centred on their origin (Emmentaler's stand on it).
    for d in 0..=9 {
        let b = e.bbox(time_sig_digit(d).unwrap()).unwrap();
        assert!(close(b.y0, -1.0, 0.02) && close(b.y1, 1.0, 0.02), "digit {d}: {b:?}");
    }
    // Marks above sit on their origin, marks below hang from it; all start at x = 0.
    for (above, below) in [(ARTIC_STACCATO_ABOVE, ARTIC_STACCATO_BELOW), (ARTIC_ACCENT_ABOVE, ARTIC_ACCENT_BELOW), (FERMATA_ABOVE, FERMATA_BELOW), (ARTIC_MARCATO_ABOVE, ARTIC_MARCATO_BELOW)] {
        let (a, b) = (e.bbox(above).unwrap(), e.bbox(below).unwrap());
        assert!(close(a.y1, 0.0, 1e-3) && close(a.x0, 0.0, 1e-3), "{a:?}");
        assert!(close(b.y0, 0.0, 1e-3) && close(b.x0, 0.0, 1e-3), "{b:?}");
        // LilyPond centres the mark's own origin on the notehead: the optical centre.
        let (cx, _) = e.anchor(above, Anchor::OpticalCenter).unwrap();
        assert!(cx > a.x0 && cx < a.x1);
    }
    // Rests: the whole rest hangs from its line, the half rest stands on it; accidentals and
    // shorter rests have no left side bearing.
    assert!(close(e.bbox(REST_WHOLE).unwrap().y0, 0.0, 1e-3));
    assert!(close(e.bbox(REST_HALF).unwrap().y1, 0.0, 1e-3));
    for code in [REST_QUARTER, REST_8TH, REST_16TH, REST_32ND, ACCIDENTAL_FLAT, ACCIDENTAL_NATURAL, ACCIDENTAL_SHARP] {
        assert!(close(e.bbox(code).unwrap().x0, 0.0, 1e-3), "U+{code:04X}");
    }
    // Clefs keep their line: the G clef's origin is the G line.
    let g = e.bbox(G_CLEF).unwrap();
    assert!(g.y0 < -4.5 && g.y1 > 2.5, "{g:?}");
    // Flags: the origin is the stem's left edge; the stem end is 0.04 sp beyond the flag's.
    assert_eq!(e.anchor(FLAG_8TH_UP, Anchor::StemUpNW), Some((0.0, -0.04)));
    assert_eq!(e.anchor(FLAG_8TH_DOWN, Anchor::StemDownSW), Some((0.0, 0.04)));
    let (sw, ne) = (e.anchor(FLAG_8TH_UP, Anchor::GraceNoteSlashSW).unwrap(), e.anchor(FLAG_8TH_UP, Anchor::GraceNoteSlashNE).unwrap());
    assert!(sw.0 < ne.0 && sw.1 > ne.1, "the slash rises to the right: {sw:?} {ne:?}");
    // Dynamics: LilyPond centres the advance box on the note.
    let (cx, cy) = e.anchor(DYNAMIC_MF, Anchor::OpticalCenter).unwrap();
    assert!(close(cx, e.advance(DYNAMIC_MF) / 2.0, 1e-3) && cy == 0.0);
    // Accidentals have cut-outs (derived from the outlines), the flat at its top right.
    let (x, y) = e.anchor(ACCIDENTAL_FLAT, Anchor::CutOutNE).unwrap();
    assert!(x > 0.1 && x < 0.4 && y < 0.0 && y > -1.0, "({x}, {y})");
    assert!(e.anchor(ACCIDENTAL_SHARP, Anchor::CutOutSW).is_some());
}

#[test]
fn braces_come_in_sizes() {
    let e = emmentaler();
    let sizes = e.brace_sizes();
    assert_eq!(sizes.len(), 576);
    assert!(sizes.windows(2).all(|w| w[0].0 <= w[1].0));
    assert!(sizes[0].0 < 2.2 && sizes[sizes.len() - 1].0 > 70.0, "{:?} .. {:?}", sizes[0], sizes[sizes.len() - 1]);
    // LilyPond chose brace177 (13.13 sp) for its piano staff of 13.1 sp; so do we.
    let code = e.brace_glyph(13.1);
    assert_eq!(e.glyph_names(code), ["brace177"]);
    // Every size starts at x = 0 and stands on y = 0 like SMuFL's brace, and the pick is the
    // closest height.
    for h in [3.0f32, 9.4, 13.1, 20.0, 40.0] {
        let code = e.brace_glyph(h);
        let b = e.bbox(code).unwrap();
        assert!(close(b.x0, 0.0, 1e-3) && close(b.y1, 0.0, 1e-3), "{b:?}");
        assert!((b.y1 - b.y0 - h).abs() <= 0.1, "{h}: {}", b.y1 - b.y0);
    }
    // SMuFL's single brace is the piano-staff size; Bravura has only that one, to stretch.
    assert_eq!(e.glyph_names(BRACE), ["brace177"]);
    assert_eq!(bravura().brace_glyph(13.1), BRACE);
    assert!(bravura().brace_sizes().is_empty());
}

#[test]
fn emmentaler_defaults_are_lilyponds() {
    let d = emmentaler().defaults();
    assert_eq!(d.staff_line_thickness, 0.1);
    assert_eq!(d.stem_thickness, 0.13);
    assert_eq!(d.beam_thickness, 0.48);
    assert_eq!(d.beam_spacing, 0.33);
    assert_eq!(d.leger_line_thickness, 0.2);
    assert_eq!(d.thin_barline_thickness, 0.19);
    assert_eq!(d.thick_barline_thickness, 0.6);
    assert_eq!(d.thin_thick_barline_separation, 0.3);
    assert_eq!(d.tie_midpoint_thickness, 0.17);
    assert_eq!(d.bracket_thickness, 0.45);
    assert_eq!(d.h_bar_thickness, 0.66);
    assert_eq!(d.text_font_family[0], "C059");
}

/// Findings that are the layout's, not the font's: (fixture, rule). Each must still occur, so
/// the list shrinks when one is fixed. Empty: dur-notes' bar of 64 sixty-fourths fits its line
/// with LilyPond's column padding (`spacing::COLUMN_PAD` 0.18).
const KNOWN_LAYOUT_FINDINGS: &[(&str, &str)] = &[];

/// Every fixture in `fixtures/m1` and `fixtures/m2` engraves with Emmentaler, in pages and endless,
/// and passes the scene checks with Emmentaler's boxes (except [`KNOWN_LAYOUT_FINDINGS`]); the
/// result's glyphs all come from the font.
#[test]
fn every_fixture_engraves_with_emmentaler() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut paths: Vec<PathBuf> = ["m1", "m2"]
        .iter()
        .flat_map(|d| std::fs::read_dir(root.join(d)).unwrap())
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "ly"))
        .collect();
    paths.sort();
    let f = emmentaler();
    let mut failures = Vec::new();
    let mut known_seen = BTreeSet::new();
    let mut engraved = 0;
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let src = std::fs::read_to_string(&path).unwrap();
        let Ok((piece, _)) = front::build(&src) else { continue };
        let notated = notation::notate(&piece);
        for opts in [Options::default(), Options::endless()] {
            let eng = layout::layout(&piece, &notated, f, &opts);
            for finding in check(&eng, f) {
                if let Some(k) = KNOWN_LAYOUT_FINDINGS.iter().find(|k| k.0 == name && k.1 == finding.rule) {
                    known_seen.insert(*k);
                    continue;
                }
                failures.push(format!("{name} ({}): {finding}", if opts.view == layout::View::Endless { "endless" } else { "pages" }));
            }
            for p in &eng.pages {
                for it in p.items.iter().chain(p.systems.iter().flat_map(|s| s.items.iter())) {
                    if let Shape::Glyph { code, .. } = it.shape {
                        assert!(f.has_glyph(code), "{name}: U+{code:04X} not in the font");
                    }
                }
            }
        }
        // The public entry point with the font chosen.
        let (eng, _) = ariolos_engrave::engrave_with_font(&src, &Options::default(), MusicFont::Emmentaler).unwrap();
        for finding in check(&eng, f) {
            if !KNOWN_LAYOUT_FINDINGS.iter().any(|k| k.0 == name && k.1 == finding.rule) {
                failures.push(format!("{name} (engrave): {finding}"));
            }
        }
        engraved += 1;
    }
    assert!(engraved > 65, "{engraved} fixtures");
    for k in KNOWN_LAYOUT_FINDINGS {
        assert!(known_seen.contains(k), "{k:?} is fixed: take it off KNOWN_LAYOUT_FINDINGS");
    }
    assert!(failures.is_empty(), "{} findings:\n{}", failures.len(), failures.join("\n"));
}

/// The font files ship unmodified next to their licence and a README (SIL OFL 1.1).
#[test]
fn emmentaler_ships_with_its_licence() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fonts/emmentaler");
    let ofl = std::fs::read_to_string(dir.join("LICENSE.OFL")).unwrap();
    assert!(ofl.contains("SIL OPEN FONT LICENSE") && ofl.contains("Reserved Font Name \"Emmentaler\""));
    let readme = std::fs::read_to_string(dir.join("README.md")).unwrap();
    assert!(readme.contains("2.26.0") && readme.contains("OFL"));
    for file in ["emmentaler-20.otf", "emmentaler-brace.otf"] {
        let data = std::fs::read(dir.join(file)).unwrap();
        let face = ttf_parser_version(&data);
        assert_eq!(face.as_deref(), Some("Version 2.26.0"), "{file}");
    }
    let f: &Font = emmentaler();
    assert!(f.versions_match());
}

fn ttf_parser_version(data: &[u8]) -> Option<String> {
    // The name table's version string, read with the same font parser through a Font.
    let json = r#"{"fontName":"x","fontVersion":"0"}"#;
    let f = Font::from_bytes(data, json).ok()?;
    f.otf_version().map(|v| format!("Version {v}"))
}

#[test]
fn emmentaler_metronome_notes_are_drawn_as_lilyponds() {
    // `\tempo` notes as LilyPond draws them (measured, at full size): the head, a stem flush
    // with its right edge ending 3 sp above the head's centre (one more per flag beyond two),
    // the flag's top at the stem's end; Emmentaler's own glyphs, not Bravura's.
    let e = emmentaler();
    let head = e.bbox(NOTEHEAD_BLACK).unwrap();
    for (code, stem) in [(0xECA5, 3.0), (0xECA7, 3.0), (0xECA9, 3.0), (0xECAB, 4.0), (0xECAD, 5.0)] {
        assert!(!e.is_fallback(code), "U+{code:04X} from Bravura");
        let b = e.bbox(code).unwrap();
        let ink = path_bounds(&e.outline(code)).unwrap();
        assert!(close(b.y0, -stem, 0.01) && close(ink.y0, -stem, 0.01), "U+{code:04X}: {b:?}");
        assert!(close(b.y1, head.y1, 0.01) && close(b.x0, 0.0, 0.01), "U+{code:04X}: {b:?}");
    }
    // The quarter: its right edge is the head's (the stem flush with it).
    assert!(close(e.bbox(0xECA5).unwrap().x1, head.x1, 0.01));
    // The augmentation dot is Emmentaler's dot, centred on the origin's height.
    let d = e.bbox(0xECB7).unwrap();
    assert!(!e.is_fallback(0xECB7) && close(d.y0, -d.y1, 0.01) && close(d.x0, 0.0, 0.01), "{d:?}");
}
