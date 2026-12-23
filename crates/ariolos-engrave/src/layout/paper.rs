//! Paper sizes of the paged view: ISO A4, B4, A3 and A2, and the American Letter, Legal and
//! Tabloid, each portrait or landscape.
//!
//! Margins and the first system's indent scale with the paper, so a larger sheet keeps A4's
//! proportions of white around the music: the top and bottom margins by the paper's height
//! over A4's 297 mm, the left and right margins and the indent by its width over A4's 210 mm
//! (A3: A4's 10 and 15 mm times 1.414). A4 is [`PageSetup::default`] exactly. A landscape sheet
//! is the portrait one turned, with the same margins at its top, bottom, left and right.

use super::PageSetup;

/// A paper size; its measures are the portrait ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Paper {
    /// 210 x 297 mm.
    #[default]
    A4,
    /// 297 x 420 mm.
    A3,
    /// 420 x 594 mm.
    A2,
    /// 250 x 353 mm (ISO), the size of many printed parts.
    B4,
    /// 8.5 x 11 in.
    Letter,
    /// 8.5 x 14 in.
    Legal,
    /// 11 x 17 in.
    Tabloid,
}

impl Paper {
    pub const ALL: [Paper; 7] = [Paper::A4, Paper::A3, Paper::A2, Paper::B4, Paper::Letter, Paper::Legal, Paper::Tabloid];

    /// The larger papers to offer for a score that does not fit this one, smallest first: the
    /// next sizes a printer in the same part of the world takes (nothing standard above
    /// Tabloid but the poster sizes, where A2 serves).
    pub fn larger(self) -> &'static [Paper] {
        match self {
            Paper::A4 | Paper::B4 => &[Paper::A3, Paper::A2],
            Paper::A3 | Paper::Tabloid => &[Paper::A2],
            Paper::A2 => &[],
            Paper::Letter | Paper::Legal => &[Paper::Tabloid, Paper::A2],
        }
    }

    /// Width and height in millimetres, portrait.
    pub fn size_mm(self) -> (f32, f32) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A2 => (420.0, 594.0),
            Paper::B4 => (250.0, 353.0),
            Paper::Letter => (215.9, 279.4),
            Paper::Legal => (215.9, 355.6),
            Paper::Tabloid => (279.4, 431.8),
        }
    }

    /// The page with its margins and indent scaled from A4's ([`PageSetup::default`]).
    pub fn setup(self) -> PageSetup {
        let a4 = PageSetup::default();
        let (width_mm, height_mm) = self.size_mm();
        let v = height_mm / a4.height_mm;
        let h = width_mm / a4.width_mm;
        PageSetup {
            width_mm,
            height_mm,
            margin_top_mm: a4.margin_top_mm * v,
            margin_bottom_mm: a4.margin_bottom_mm * v,
            margin_left_mm: a4.margin_left_mm * h,
            margin_right_mm: a4.margin_right_mm * h,
            indent_mm: a4.indent_mm * h,
        }
    }

    /// [`Paper::setup`], with `landscape` the sheet turned.
    pub fn oriented(self, landscape: bool) -> PageSetup {
        let p = self.setup();
        if landscape {
            PageSetup { width_mm: p.height_mm, height_mm: p.width_mm, ..p }
        } else {
            p
        }
    }

    /// The setting's name: `a4`, `a3`, `a2`, `b4`, `letter`, `legal`, `tabloid`.
    pub fn name(self) -> &'static str {
        match self {
            Paper::A4 => "a4",
            Paper::A3 => "a3",
            Paper::A2 => "a2",
            Paper::B4 => "b4",
            Paper::Letter => "letter",
            Paper::Legal => "legal",
            Paper::Tabloid => "tabloid",
        }
    }

    /// The name in a message: `A4`, `Letter`.
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
            Paper::B4 => "B4",
            Paper::Letter => "Letter",
            Paper::Legal => "Legal",
            Paper::Tabloid => "Tabloid",
        }
    }

    /// The paper of a [`Paper::name`].
    pub fn from_name(name: &str) -> Option<Paper> {
        Paper::ALL.into_iter().find(|p| p.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a4_is_the_default_page() {
        assert_eq!(Paper::A4.setup(), PageSetup::default());
        assert_eq!(Paper::default(), Paper::A4);
    }

    #[test]
    fn larger_papers_scale_their_margins() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let a3 = Paper::A3.setup();
        assert_eq!((a3.width_mm, a3.height_mm), (297.0, 420.0));
        // Vertical margins by 420 / 297, horizontal ones and the indent by 297 / 210: both 1.414.
        assert!(close(a3.margin_top_mm, 14.1414) && close(a3.margin_bottom_mm, 14.1414), "{a3:?}");
        assert!(close(a3.margin_left_mm, 21.2143) && close(a3.margin_right_mm, 21.2143), "{a3:?}");
        assert!(close(a3.indent_mm, 21.2143), "{a3:?}");
        let a2 = Paper::A2.setup();
        assert_eq!((a2.width_mm, a2.height_mm), (420.0, 594.0));
        assert_eq!((a2.margin_top_mm, a2.margin_bottom_mm), (20.0, 20.0));
        assert_eq!((a2.margin_left_mm, a2.margin_right_mm, a2.indent_mm), (30.0, 30.0, 30.0));
    }

    #[test]
    fn a_landscape_sheet_is_the_portrait_one_turned() {
        for p in Paper::ALL {
            let (up, across) = (p.oriented(false), p.oriented(true));
            assert_eq!(up, p.setup());
            assert_eq!((across.width_mm, across.height_mm), (up.height_mm, up.width_mm), "{p:?}");
            assert!(across.width_mm > across.height_mm, "{p:?}");
            assert_eq!(PageSetup { width_mm: up.width_mm, height_mm: up.height_mm, ..across }, up, "{p:?}");
        }
    }

    #[test]
    fn the_papers_offered_are_larger_both_ways() {
        for p in Paper::ALL {
            let mut last = p.size_mm();
            for q in p.larger() {
                let (w, h) = q.size_mm();
                assert!(w > last.0 && h > last.1, "{p:?}: {q:?}");
                last = (w, h);
            }
        }
    }

    #[test]
    fn names_round_trip() {
        for p in Paper::ALL {
            assert_eq!(Paper::from_name(p.name()), Some(p));
            assert_eq!(p.label().to_lowercase(), p.name());
        }
        assert_eq!(Paper::from_name("A3"), None);
        assert_eq!(Paper::from_name("b5"), None);
    }
}
