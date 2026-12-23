//! Scene dump: one line per item, for checks.
//!
//! Text format, version 2.
//! Fields are separated by single spaces; the last field of `ITEM` (the detail) is the rest of
//! the line.
//!
//! ```text
//! #ariolos-engrave-dump 2
//! PAGE <page> <width> <height>
//! ITEM <page> - <role> <element id or -> <staff or -> <address or -> <x0> <y0> <x1> <y1> <detail>
//! SYSTEM <page> <system> <origin_x> <origin_y> <first_measure> <last_measure> <staff_tops>[ staves=<ids>]
//! ITEM <page> <system> <role> ...
//! ```
//!
//! - `PAGE` is followed by its page items (system `-`), then by `SYSTEM` and the items of
//!   each system. Pages and systems are numbered from 0; system numbers run through the whole
//!   piece (not per page), like the SVG `data-system`.
//! - All coordinates are page coordinates in staff spaces, y down, with three decimals. A
//!   system's items are moved by its origin. `staff_tops` are the system-relative y of each
//!   shown staff's top line, comma separated (`-` if none). `staves=` follows only when the
//!   system shows some of the piece's staves ([`crate::scene::System::staves`] is not empty):
//!   the staff numbers of `staff_tops`, in order, comma separated. Without it, the system
//!   shows every staff and `staff_tops` is indexed by staff number.
//! - Box (`x0 y0 x1 y1`): glyph = font box scaled and placed; line = the stroke (butt caps,
//!   half a width to each side); polygon = bounds of its points; path = exact bounds with
//!   curve extrema; text = from the text font ([`crate::text::bounds`]): horizontally its
//!   advance (anchored start to start + width, kerning included), vertically the ink of its
//!   glyphs around the baseline.
//! - Detail: glyph `U+E0A4`; line `w=0.13`; polygon `n=<points>`; path `n=<commands>`; text
//!   the string in double quotes with `\"` `\\` `\n` `\r` `\t` escapes, then
//!   ` missing=U+0416,U+4E2D` when the text font lacks characters (drawn empty, average width).
//! - Roles are snake_case ([`role_name`]); element ids have spaces replaced by `_`.
//! - Address: [`crate::scene::Engraving::address`] (README, "Addresses"), with a leading `~`
//!   on a derived item (`~s:0` for a staff line); `-` for an item without one.

use std::fmt::Write as _;

use crate::font::{path_bounds, Font};
use crate::scene::{Engraving, Item, Rect, Role, Shape};
use crate::text;

/// The dump of a whole engraving.
pub fn dump(eng: &Engraving, font: &Font) -> String {
    let mut out = String::from("#ariolos-engrave-dump 2\n");
    let mut system_no = 0usize;
    for (pi, page) in eng.pages.iter().enumerate() {
        let _ = write!(out, "PAGE {pi} ");
        fixed3(&mut out, page.width);
        out.push(' ');
        fixed3(&mut out, page.height);
        out.push('\n');
        for item in &page.items {
            write_item(&mut out, eng, font, pi, None, (0.0, 0.0), item);
        }
        for sys in &page.systems {
            let _ = write!(out, "SYSTEM {pi} {system_no} ");
            fixed3(&mut out, sys.origin.0);
            out.push(' ');
            fixed3(&mut out, sys.origin.1);
            let _ = write!(out, " {} {} ", sys.first_measure, sys.last_measure);
            if sys.staff_tops.is_empty() {
                out.push('-');
            }
            for (i, t) in sys.staff_tops.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                fixed3(&mut out, *t);
            }
            if !sys.staves.is_empty() {
                out.push_str(" staves=");
                for (i, staff) in sys.staves.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    let _ = write!(out, "{staff}");
                }
            }
            out.push('\n');
            for item in &sys.items {
                write_item(&mut out, eng, font, pi, Some(system_no), sys.origin, item);
            }
            system_no += 1;
        }
    }
    out
}

fn write_item(
    out: &mut String,
    eng: &Engraving,
    font: &Font,
    page: usize,
    system: Option<usize>,
    origin: (f32, f32),
    item: &Item,
) {
    let _ = write!(out, "ITEM {page} ");
    match system {
        Some(s) => {
            let _ = write!(out, "{s}");
        }
        None => out.push('-'),
    }
    let _ = write!(out, " {} ", role_name(item.role));
    match item.element.and_then(|i| eng.elements.get(i as usize)) {
        Some(e) => out.extend(
            e.id.chars()
                .map(|c| if c.is_whitespace() { '_' } else { c }),
        ),
        None => out.push('-'),
    }
    out.push(' ');
    match item.staff {
        Some(s) => {
            let _ = write!(out, "{s}");
        }
        None => out.push('-'),
    }
    out.push(' ');
    if item.addr.is_none() {
        out.push('-');
    } else {
        if item.addr.derived {
            out.push('~');
        }
        eng.write_address(out, &item.addr.target);
    }
    let b = item_bounds(&item.shape, font).translate(origin.0, origin.1);
    for v in [b.x0, b.y0, b.x1, b.y1] {
        out.push(' ');
        fixed3(out, v);
    }
    out.push(' ');
    match &item.shape {
        Shape::Glyph { code, .. } => {
            let _ = write!(out, "U+{code:04X}");
        }
        Shape::Line { width, .. } => {
            out.push_str("w=");
            fixed3_trimmed(out, *width);
        }
        Shape::Polygon { points } => {
            let _ = write!(out, "n={}", points.len());
        }
        Shape::Path { cmds } => {
            let _ = write!(out, "n={}", cmds.len());
        }
        Shape::Text { text, style, .. } => {
            out.push('"');
            for c in text.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 || c as u32 == 0x7F => {
                        let _ = write!(out, "\\u{{{:x}}}", c as u32);
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            let missing = text::missing(text, *style);
            for (i, c) in missing.iter().enumerate() {
                out.push_str(if i == 0 { " missing=" } else { "," });
                let _ = write!(out, "U+{:04X}", *c as u32);
            }
        }
    }
    out.push('\n');
}

/// The box of a shape in its own coordinates (system-relative inside a system), y down.
pub fn item_bounds(shape: &Shape, font: &Font) -> Rect {
    match shape {
        Shape::Glyph { code, x, y, scale } => match font.bbox(*code) {
            Some(b) => Rect::new(
                x + b.x0 * scale,
                y + b.y0 * scale,
                x + b.x1 * scale,
                y + b.y1 * scale,
            ),
            // A glyph the font lacks has no extent; keep its place.
            None => Rect::new(*x, *y, *x, *y),
        },
        Shape::Line {
            x0,
            y0,
            x1,
            y1,
            width,
        } => {
            let (dx, dy) = (x1 - x0, y1 - y0);
            let len = (dx * dx + dy * dy).sqrt();
            if len == 0.0 {
                return Rect::new(*x0, *y0, *x0, *y0);
            }
            // Corners of the stroke rectangle: butt caps, so it ends exactly at the end points.
            let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
            let xs = [x0 + nx, x0 - nx, x1 + nx, x1 - nx];
            let ys = [y0 + ny, y0 - ny, y1 + ny, y1 - ny];
            Rect::new(
                xs.iter().copied().fold(f32::INFINITY, f32::min),
                ys.iter().copied().fold(f32::INFINITY, f32::min),
                xs.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                ys.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            )
        }
        Shape::Polygon { points } => {
            let mut it = points.iter();
            let Some(&(x, y)) = it.next() else {
                return Rect::default();
            };
            it.fold(Rect::new(x, y, x, y), |r, &(x, y)| {
                r.union(&Rect::new(x, y, x, y))
            })
        }
        Shape::Path { cmds } => path_bounds(cmds).unwrap_or_default(),
        Shape::Text {
            text,
            x,
            y,
            size,
            style,
            anchor,
        } => text::bounds(text, *x, *y, *size, *style, *anchor),
    }
}

/// Snake_case name of a role, as used in the dump and as the SVG `class`.
pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::StaffLine => "staff_line",
        Role::LedgerLine => "ledger_line",
        Role::BarLine => "bar_line",
        Role::Clef => "clef",
        Role::KeySignature => "key_signature",
        Role::TimeSignature => "time_signature",
        Role::NoteHead => "note_head",
        Role::Stem => "stem",
        Role::Flag => "flag",
        Role::Beam => "beam",
        Role::Accidental => "accidental",
        Role::Dot => "dot",
        Role::Rest => "rest",
        Role::Tie => "tie",
        Role::Glissando => "glissando",
        Role::Slur => "slur",
        Role::Ottava => "ottava",
        Role::Articulation => "articulation",
        Role::Dynamic => "dynamic",
        Role::Hairpin => "hairpin",
        Role::Text => "text",
        Role::Tempo => "tempo",
        Role::RehearsalMark => "rehearsal_mark",
        Role::TextMark => "text_mark",
        Role::Tuplet => "tuplet",
        Role::InstrumentName => "instrument_name",
        Role::Brace => "brace",
        Role::Bracket => "bracket",
        Role::SystemBar => "system_bar",
        Role::Lyric => "lyric",
        Role::GraceSlash => "grace_slash",
        Role::Volta => "volta",
        Role::Title => "title",
        Role::Other => "other",
    }
}

/// Exactly three decimals; `-0.000` is written `0.000`.
fn fixed3(out: &mut String, v: f32) {
    let r = (f64::from(v) * 1000.0).round() as i64;
    if r < 0 {
        out.push('-');
    }
    let a = r.unsigned_abs();
    let _ = write!(out, "{}.{:03}", a / 1000, a % 1000);
}

/// Three decimals with trailing zeros removed (`0.13`, `1`).
fn fixed3_trimmed(out: &mut String, v: f32) {
    let mut s = String::new();
    fixed3(&mut s, v);
    let t = s.trim_end_matches('0').trim_end_matches('.');
    out.push_str(t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::bravura;
    use crate::scene::{Addr, Element, EventPart, HeaderField, NamePart, Page, PathCmd, System, Target, TextAnchor, TextStyle};

    fn s3(v: f32) -> String {
        let mut s = String::new();
        fixed3(&mut s, v);
        s
    }

    #[test]
    fn fixed_numbers() {
        assert_eq!(s3(0.0), "0.000");
        assert_eq!(s3(-0.0001), "0.000");
        assert_eq!(s3(-1.5), "-1.500");
        assert_eq!(s3(12.3456), "12.346");
        let mut t = String::new();
        fixed3_trimmed(&mut t, 0.13);
        fixed3_trimmed(&mut t, 2.0);
        assert_eq!(t, "0.132");
    }

    #[test]
    fn line_boxes() {
        let f = bravura();
        let b = item_bounds(
            &Shape::Line {
                x0: 1.0,
                y0: 2.0,
                x1: 5.0,
                y1: 2.0,
                width: 0.2,
            },
            f,
        );
        assert_eq!((b.x0, b.x1), (1.0, 5.0));
        assert!((b.y0 - 1.9).abs() < 1e-6 && (b.y1 - 2.1).abs() < 1e-6);
        let b = item_bounds(
            &Shape::Line {
                x0: 3.0,
                y0: 0.0,
                x1: 3.0,
                y1: -4.0,
                width: 0.12,
            },
            f,
        );
        assert!((b.x0 - 2.94).abs() < 1e-6 && (b.x1 - 3.06).abs() < 1e-6);
        assert_eq!((b.y0, b.y1), (-4.0, 0.0));
        // A diagonal stroke is wider than its end points by the rotated half width.
        let b = item_bounds(
            &Shape::Line {
                x0: 0.0,
                y0: 0.0,
                x1: 4.0,
                y1: 4.0,
                width: 1.0,
            },
            f,
        );
        assert!(b.x0 < -0.3 && b.x1 > 4.3, "{b:?}");
    }

    #[test]
    fn dump_of_a_small_scene() {
        let it = |shape, role, element, staff, addr| Item {
            shape,
            role,
            element,
            staff,
            addr,
        };
        let eng = Engraving {
            pages: vec![Page {
                width: 50.0,
                height: 30.0,
                items: vec![it(
                    Shape::Text {
                        text: "He said \"hi\"\\\n".into(),
                        x: 25.0,
                        y: 3.0,
                        size: 2.0,
                        style: TextStyle::Regular,
                        anchor: TextAnchor::Middle,
                    },
                    Role::Title,
                    None,
                    None,
                    Addr::of(Target::Header(HeaderField::Title)),
                )],
                systems: vec![System {
                    origin: (5.0, 10.0),
                    first_measure: 0,
                    last_measure: 3,
                    staves: vec![],
                    staff_tops: vec![0.0, 9.0],
                    measure_x: vec![],
                    items: vec![
                        it(
                            Shape::Glyph {
                                code: 0xE0A4,
                                x: 2.0,
                                y: 1.0,
                                scale: 1.0,
                            },
                            Role::NoteHead,
                            Some(0),
                            Some(0),
                            Addr::of(Target::Event { element: 0, part: EventPart::Head(1) }),
                        ),
                        it(
                            Shape::Path {
                                cmds: vec![
                                    PathCmd::Move(0.0, 0.0),
                                    PathCmd::Cubic(0.0, 4.0, 3.0, 4.0, 3.0, 0.0),
                                    PathCmd::Close,
                                ],
                            },
                            Role::Tie,
                            None,
                            Some(1),
                            Addr::derived(Target::Staff { staff: 1, part: NamePart::Whole }),
                        ),
                        it(
                            Shape::Polygon {
                                points: vec![(0.0, 0.0), (2.0, 0.5), (2.0, 1.0)],
                            },
                            Role::Beam,
                            None,
                            None,
                            Addr::NONE,
                        ),
                    ],
                }],
            }],
            elements: vec![Element {
                id: "up per.1:0".into(),
                stream: "upper".into(),
                label: 1,
                index: 0,
                onset: None,
            }],
            staff_space_mm: 1.75,
            warnings: Vec::new(),
        };
        let d = dump(&eng, bravura());
        let lines: Vec<&str> = d.lines().collect();
        assert_eq!(lines[0], "#ariolos-engrave-dump 2");
        assert_eq!(lines[1], "PAGE 0 50.000 30.000");
        assert!(lines[2].starts_with("ITEM 0 - title - - h:title "), "{}", lines[2]);
        assert!(
            lines[2].ends_with(" \"He said \\\"hi\\\"\\\\\\n\""),
            "{}",
            lines[2]
        );
        // The title's box is the text font's: its advance centred on x 25, its ink from about
        // the cap height above the baseline.
        let p: Vec<f32> = lines[2]
            .split(' ')
            .skip(7)
            .take(4)
            .map(|v| v.parse().unwrap())
            .collect();
        let b = text::bounds(
            "He said \"hi\"\\\n",
            25.0,
            3.0,
            2.0,
            TextStyle::Regular,
            TextAnchor::Middle,
        );
        for (got, want) in p.iter().zip([b.x0, b.y0, b.x1, b.y1]) {
            assert!((got - want).abs() < 0.0006, "{p:?} {b:?}");
        }
        let w = text::measure("He said \"hi\"\\\n", 2.0, TextStyle::Regular);
        assert!(
            (b.x1 - b.x0 - w).abs() < 1e-4 && (p[1] - (3.0 - 2.0 * 0.722)).abs() < 0.1,
            "{p:?}"
        );
        assert_eq!(lines[3], "SYSTEM 0 0 5.000 10.000 0 3 0.000,9.000");
        // The notehead box: origin (2, 1) plus system origin (5, 10); the font box is 0..1.18 by -0.5..0.5.
        assert_eq!(
            lines[4],
            "ITEM 0 0 note_head up_per.1:0 0 n:up_per.1:0/h1 7.000 10.500 8.180 11.500 U+E0A4"
        );
        // The tie path peaks at y = 3 (curve extremum), not at its control points' y = 4.
        assert_eq!(lines[5], "ITEM 0 0 tie - 1 ~s:1 5.000 10.000 8.000 13.000 n=3");
        assert_eq!(lines[6], "ITEM 0 0 beam - - - 5.000 10.000 7.000 11.000 n=3");
    }

    #[test]
    fn the_system_line_names_the_shown_staves_only_when_some_are_hidden() {
        let sys = |staves: Vec<u16>, tops: Vec<f32>| System {
            origin: (0.0, 1.0),
            first_measure: 0,
            last_measure: 1,
            staves,
            staff_tops: tops,
            measure_x: vec![],
            items: vec![],
        };
        let eng = Engraving {
            pages: vec![Page {
                width: 10.0,
                height: 10.0,
                items: vec![],
                systems: vec![
                    sys(vec![], vec![0.0, 9.0, 18.0]),
                    sys(vec![0, 2], vec![0.0, 9.5]),
                    sys(vec![4], vec![0.0]),
                ],
            }],
            elements: vec![],
            staff_space_mm: 1.0,
            warnings: Vec::new(),
        };
        let d = dump(&eng, bravura());
        let lines: Vec<&str> = d.lines().filter(|l| l.starts_with("SYSTEM")).collect();
        assert_eq!(
            lines,
            [
                "SYSTEM 0 0 0.000 1.000 0 1 0.000,9.000,18.000",
                "SYSTEM 0 1 0.000 1.000 0 1 0.000,9.500 staves=0,2",
                "SYSTEM 0 2 0.000 1.000 0 1 0.000 staves=4",
            ]
        );
    }

    #[test]
    fn systems_number_through_the_piece_and_may_have_no_staves() {
        let sys = |y: f32| System {
            origin: (0.0, y),
            first_measure: 0,
            last_measure: 1,
            staves: vec![],
            staff_tops: vec![],
            measure_x: vec![],
            items: vec![],
        };
        let page = |ys: &[f32]| Page {
            width: 10.0,
            height: 10.0,
            items: vec![],
            systems: ys.iter().map(|y| sys(*y)).collect(),
        };
        let eng = Engraving {
            pages: vec![page(&[1.0, 5.0]), page(&[2.0])],
            elements: vec![],
            staff_space_mm: 1.0,
            warnings: Vec::new(),
        };
        let d = dump(&eng, bravura());
        assert_eq!(
            d,
            "#ariolos-engrave-dump 2\nPAGE 0 10.000 10.000\nSYSTEM 0 0 0.000 1.000 0 1 -\nSYSTEM 0 1 0.000 5.000 0 1 -\n\
             PAGE 1 10.000 10.000\nSYSTEM 1 2 0.000 2.000 0 1 -\n"
        );
    }
}
