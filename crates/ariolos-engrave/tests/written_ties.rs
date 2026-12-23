use ariolos_engrave::app::{self, Request};
use ariolos_engrave::dump::item_bounds;
use ariolos_engrave::font::MusicFont;
use ariolos_engrave::front;
use ariolos_engrave::layout::{columns, ties};
use ariolos_engrave::layout::{Options, PageSetup, View};
use ariolos_engrave::notation::{self, Dir};
use ariolos_engrave::scene::{PathCmd, Role, Shape};
use ariolos_engrave::source::Lines;

const SIDES: &str = include_str!("fixtures/m8/tie-directions-per-head.ly");
const HALF: &str = include_str!("fixtures/m8/half-tie-chord-members.ly");

#[test]
fn chord_heads_share_direction_order_for_written_and_sounding_ties() {
    let source = HALF.replace(r"cs''4\repeatTie f''2.\laissezVibrer", r"<c'\laissezVibrer e'~>2 <c' e'>2");
    let (piece, warnings) = front::build(&source).unwrap();
    assert!(warnings.is_empty());
    let n = notation::notate(&piece);
    let links = ties::collect(&piece, &n, piece.measures.len());
    let held = links.iter().find(|l| l.from.measure == 0).unwrap();
    assert_eq!((held.from_head, held.dir), (1, Dir::Up));
    let first = columns::measure_columns(&piece, 0, &n.measures[0], MusicFont::Bravura.font());
    assert_eq!(first.columns[0].half_ties[0].dir, Dir::Down);
}

#[test]
fn inward_chord_ties_leave_white_between_their_crescents() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (score, _) = ariolos_engrave::engrave_with_font(SIDES, &Options::default(), font).unwrap();
        let curve = |head| {
            let address = format!("n:mel.1:0/t{head}");
            let item = score.pages.iter().flat_map(|p| &p.systems).flat_map(|s| &s.items)
                .find(|item| score.address(&item.addr) == address).unwrap();
            item_bounds(&item.shape, font.font())
        };
        let (lower, upper) = (curve(0), curve(1));
        assert!(lower.y0 > upper.y1 + 0.1, "{font:?}: {lower:?}, {upper:?}");
    }
}

#[test]
fn incoming_written_and_sounding_ties_stay_separately_legible() {
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for directions in [("", ""), ("^", ""), ("_", "^"), ("_", "_"), ("^", "^")] {
            let source = HALF.replace(r"c'2~ c'2\repeatTie", &format!(r"c'2{}~ c'2{}\repeatTie", directions.0, directions.1));
            let (score, _) = ariolos_engrave::engrave_with_font(&source, &Options::default(), font).unwrap();
            let curve = |address| {
                let item = score.pages.iter().flat_map(|p| &p.systems).flat_map(|s| &s.items)
                    .find(|item| score.address(&item.addr) == address).unwrap();
                item_bounds(&item.shape, font.font())
            };
            let (written, held) = (curve("n:mel.4:1/m0"), curve("n:mel.4:0/t0"));
            assert!(written.y1 + 0.08 < held.y0 || held.y1 + 0.08 < written.y0, "{font:?} {directions:?}: {written:?}, {held:?}");
        }
    }
}

#[test]
fn a_tie_keeps_its_side_and_source_on_both_sides_of_a_system_break() {
    let mut source =
        String::from("\\version \"2.26.0\"\n\\language \"english\"\n\\header { tagline = ##f }\n");
    let mut refs = Vec::new();
    for i in 1..=12 {
        let tie = if i == 12 {
            ""
        } else if i % 2 == 0 {
            "_~"
        } else {
            "^~"
        };
        source.push_str(&format!("mel.{i} = {{ c'1{tie} }}\n"));
        refs.push(format!("\\mel.{i} |"));
    }
    source.push_str(&format!(
        "mel = {{ \\clef treble \\key c \\major \\time 4/4 {} }}\n",
        refs.join(" ")
    ));
    source.push_str(
        r#"\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }"#,
    );
    let options = Options {
        view: View::Pages(PageSetup {
            width_mm: 75.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let (score, _) = ariolos_engrave::engrave_with_font(&source, &options, font).unwrap();
        let mut halves = [0; 11];
        for system in score.pages.iter().flat_map(|p| &p.systems) {
            for tie in system.items.iter().filter(|i| i.role == Role::Tie) {
                let addr = score.address(&tie.addr);
                let bar: usize = addr
                    .strip_prefix("n:mel.")
                    .unwrap()
                    .strip_suffix(":0/t0")
                    .unwrap()
                    .parse()
                    .unwrap();
                let Shape::Path { cmds } = &tie.shape else {
                    panic!("expected a tie path")
                };
                let [PathCmd::Move(_, end), PathCmd::Cubic(_, control, ..), ..] = cmds.as_slice()
                else {
                    panic!("expected a curved tie")
                };
                assert_eq!(control < end, bar % 2 == 1, "{addr}");
                halves[bar - 1] += 1;
            }
        }
        assert!(halves.contains(&2), "fixture must break a tie: {halves:?}");
        assert!(halves.into_iter().all(|n| (1..=2).contains(&n)));
    }
}

#[test]
fn a_written_direction_belongs_to_the_tied_member_or_chord() {
    let (piece, warnings) = front::build(SIDES).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let links = ties::collect(&piece, &notation::notate(&piece), piece.measures.len());
    let directions: Vec<_> = links
        .iter()
        .map(|l| (l.from.measure, l.from_head, l.dir))
        .collect();
    assert_eq!(
        directions,
        [
            (0, 0, Dir::Up),
            (0, 1, Dir::Down),
            (1, 0, Dir::Up),
            (1, 1, Dir::Up),
            (2, 0, Dir::Down),
            (3, 0, Dir::Up)
        ]
    );
}

#[test]
fn half_ties_keep_their_head_dots_accidentals_and_barline_clear() {
    let (piece, warnings) = front::build(HALF).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let n = notation::notate(&piece);
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        let face = font.font();
        let mut counts = Vec::new();
        for (k, measure) in n.measures.iter().enumerate() {
            let mc = columns::measure_columns(&piece, k, measure, face);
            let mut total = 0;
            for col in &mc.columns {
                for tie in &col.half_ties {
                    total += 1;
                    assert!((tie.x1 - tie.x0 - 1.75).abs() < 0.001);
                    let ext = &col.extents[tie.staff];
                    assert!(ext.left <= tie.x0 + 0.001 && ext.right >= tie.x1 - 0.001);
                    let note = col
                        .notes
                        .iter()
                        .find(|n| n.event == tie.event && n.voice == tie.voice)
                        .unwrap();
                    if k == 0 && tie.event == 0 {
                        assert!(tie.x1 < note.accidentals[0].bounds.x0);
                    }
                    if k == 5 {
                        let dot_right = note
                            .dots
                            .iter()
                            .map(|dot| {
                                dot.x
                                    + columns::bbox(
                                        face,
                                        ariolos_engrave::smufl::AUGMENTATION_DOT,
                                        note.scale,
                                    )
                                    .x1
                            })
                            .reduce(f32::max)
                            .unwrap();
                        assert!(tie.x0 >= dot_right);
                    }
                    if k == 2 {
                        assert_eq!(tie.dir, if tie.event == 0 { Dir::Up } else { Dir::Down });
                    }
                }
            }
            counts.push(total);
        }
        assert_eq!(counts, [2, 2, 6, 1, 0, 1]);
        for endless in [true, false] {
            let engraved = app::engrave(
                HALF,
                &Request {
                    font,
                    endless,
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(engraved.warnings.is_empty(), "{:?}", engraved.warnings);
            let source = Lines::new(HALF);
            let mut anchors = Vec::new();
            for (i, page) in engraved.engraving.pages.iter().enumerate() {
                anchors.extend(engraved.anchors(i, &source));
                for sys in &page.systems {
                    let bars: Vec<_> = sys
                        .items
                        .iter()
                        .filter(|p| p.role == Role::BarLine)
                        .map(|p| item_bounds(&p.shape, face))
                        .collect();
                    for t in sys.items.iter().filter(|i| {
                        i.role == Role::Tie && engraved.engraving.address(&i.addr).contains("/m")
                    }) {
                        let ink = item_bounds(&t.shape, face);
                        assert!(bars.iter().all(|b| b.x1 < ink.x0 || ink.x1 < b.x0));
                    }
                }
            }
            let mut count = 0;
            for a in anchors
                .iter()
                .filter(|a| a.role == Role::Tie && a.addr.contains("/m"))
            {
                let line = HALF.lines().nth(a.line as usize - 1).unwrap();
                let token = line[a.col as usize..].trim_start_matches(['^', '_']);
                assert!(
                    token.starts_with(r"\repeatTie") || token.starts_with(r"\laissezVibrer"),
                    "{a:?}"
                );
                count += 1;
            }
            // A chord-wide mark supplies one clickable source token for all its curves.
            assert_eq!(count, 8);
        }
    }
}

#[test]
fn a_tie_across_a_clef_leaves_both_the_clef_and_the_repeated_sharp_clear() {
    let source = include_str!("fixtures/m8/mid-acc.ly");
    let across_bar = source.replace(
        r"cs'4~ \clef bass cs'4 cs'4 c'4",
        r"cs'4 cs'4 cs'4 cs'4~",
    ).replace(
        r"cs'4 \clef treble \slashedGrace { cs'16 } cs'4 cs'4 c'4",
        r"cs'4 cs'4 cs'4 c'4",
    ).replace(r"\mel.2 | \mel.3", r"\mel.2 | \clef bass \mel.3");
    for font in [MusicFont::Emmentaler, MusicFont::Bravura] {
        for (src, address) in [(source, "n:mel.2:0/t0"), (across_bar.as_str(), "n:mel.2:3/t0")] {
            for view in [View::Endless, View::Pages(PageSetup::default())] {
                let (score, warnings) = ariolos_engrave::engrave_with_font(src, &Options { view, ..Options::default() }, font).unwrap();
                assert!(warnings.is_empty(), "{warnings:?}");
                let systems = score.pages.iter().flat_map(|p| &p.systems);
                let mut arcs = Vec::new();
                for s in systems {
                    for tie in s.items.iter().filter(|i| i.role == Role::Tie) {
                        assert_eq!(score.address(&tie.addr), address);
                        let arc = item_bounds(&tie.shape, font.font());
                        assert!(arc.x1 - arc.x0 >= ties::MIN_LENGTH, "{font:?}: {arc:?}");
                        assert!(arc.y1 - arc.y0 < 1.0, "tie must not jump to the new staff position");
                        for sign in s.items.iter().filter(|i| matches!(i.role, Role::Clef | Role::Accidental)) {
                            let b = item_bounds(&sign.shape, font.font());
                            assert!(arc.x1 + 0.14 <= b.x0 || b.x1 + 0.14 <= arc.x0, "{font:?}: {arc:?}, {b:?}");
                        }
                        arcs.push(arc);
                    }
                }
                assert_eq!(arcs.len(), 2);
                assert!(arcs[0].y0 > arcs[1].y1 + 3.0, "arcs must follow their own heads");
            }
        }
    }
}
