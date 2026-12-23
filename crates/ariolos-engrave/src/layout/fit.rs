//! Fit: the largest staff size at which a score fits its paper, never larger than the set size
//! and never smaller than [`FIT_MIN_MM`].
//!
//! Sizes are counted in hundredths of a millimetre per staff space. The search engraves at the
//! set size first; when that fits, it is the result, the same engraving as the fixed size. Else
//! it estimates the next size from the shortfall ([`Verdict::of`]) and, once a size fits,
//! bisects between the largest size that fitted and the smallest that did not until they are
//! [`GAP`] apart. At most [`MAX_ENGRAVINGS`] engravings, plus one at the floor when none fitted.
//! The result is always an engraving the search made and judged: line and page breaks jitter
//! by a few per cent between sizes, so a size between two judged ones is never assumed to fit.
//!
//! A score fits when no lone system is taller than its page at its least distances
//! ([`super::pages::PageShort`]) and no system is wider than its line ([`LineShort`]). When even
//! the floor does not fit, the floor's engraving is the result, squeezed and warned as a fixed
//! size is (`layout.overfull`), with one more warning `layout.fit` ([`warning`]).
//!
//! The larger-paper notice ([`Advice`], [`super::layout_outcome`]) asks whether a paper holds the
//! score as the click's fit would: with every staff shown, one engraving at the floor (no short
//! page and no wide line, what the fit reaches at the latest); with hiding, the fit's search
//! itself, since there the line breaks decide which staves show. So an offered paper cannot fail
//! after the click.

use super::pages::PageShort;
use super::paper::Paper;

/// The smallest staff space the fit takes: 1.23 mm, a 14 pt staff (1.2347 mm) on the
/// 0.01 mm grid. A set size below it
/// is its own floor; fixed sizes go down to [`crate::app::STAFF_SPACE_MM`]'s 1.0 mm.
pub const FIT_MIN_MM: f32 = 1.23;
/// Most engravings of a search before the one at the floor.
pub const MAX_ENGRAVINGS: u32 = 6;
/// The search stops when the largest size that fitted and the smallest that did not are this
/// close (hundredths of a millimetre).
pub const GAP: u16 = 2;
/// The estimated size is taken this much smaller, so the estimate tends to fit.
const ESTIMATE_MARGIN: f32 = 0.995;

/// A paper larger than the one asked for is not engraved when the estimate of the size it needs
/// is below this share of the floor: none of 20 such predictions on 33 scores held.
/// The estimate only saves time; it never promises ([`Advice`]). Not with hiding, where
/// a system's height depends on its line breaks, so the estimate does not carry to another paper.
pub const TRY_SHARE: f32 = 0.95;

/// What the larger-paper notice says of a paged engraving that does not fit
/// ([`super::Outcome::advice`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    /// Fit is off, the set size does not fit, and the fit holds the score on this paper:
    /// fitting the staff size is enough.
    FitHolds,
    /// The fit does not hold the score on this paper; the smallest larger paper on which it
    /// does, or `None` when none does.
    Larger(Option<Paper>),
}

/// Fit the staff size to the paper ([`super::Options::fit`]); the set size
/// ([`super::Options::staff_space_mm`]) is the largest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The smallest staff space in millimetres.
    pub min_mm: f32,
}

impl Default for Fit {
    fn default() -> Fit {
        Fit { min_mm: FIT_MIN_MM }
    }
}

/// What a fit found ([`super::layout_report`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitOutcome {
    /// The engraving fits its paper; `false` at the floor when it does not.
    pub fits: bool,
    /// The staff space engraved.
    pub staff_space_mm: f32,
    /// Engravings the search made.
    pub engravings: u32,
}

/// A system wider than its line: a bar that does not fit even at its least widths (drawn at its
/// rods, beyond the right margin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineShort {
    /// System index from 0 over the whole score.
    pub system: usize,
    /// Page index from 0.
    pub page: usize,
    /// How much wider than its line the system is (sp).
    pub excess_sp: f32,
    /// The line's width (sp).
    pub target_sp: f32,
}

/// What the search reads of one engraving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    pub fits: bool,
    /// Factor on the staff size estimated to fit (1 when it fits).
    pub factor: f32,
}

impl Verdict {
    /// The verdict on an engraving with these short pages and wide lines. The estimate: a
    /// system's height and a bar's least width in staff spaces barely change with the staff
    /// size, while the page's room and the line's width in staff spaces grow as the size
    /// shrinks; so a page short by `e` of its room `U` needs the size times `1 / (1 + e / U)`,
    /// a line `x` too wide for its width `w` the size times `w / (w + x)`. The title block is in
    /// staff spaces too, so it cancels.
    pub fn of(short: &[PageShort], wide: &[LineShort]) -> Verdict {
        let mut factor = 1.0f32;
        for p in short {
            if p.room_sp > 0.0 && p.short_sp > 0.0 {
                factor = factor.min(1.0 / (1.0 + p.short_sp / p.room_sp));
            }
        }
        for l in wide {
            if l.target_sp > 0.0 && l.excess_sp > 0.0 {
                factor = factor.min(l.target_sp / (l.target_sp + l.excess_sp));
            }
        }
        Verdict { fits: short.is_empty() && wide.is_empty(), factor }
    }
}

/// The result of [`search`]: the engraving taken, its size in hundredths of a millimetre,
/// whether it fits, and how many engravings were made.
#[derive(Debug, Clone, PartialEq)]
pub struct Found<T> {
    pub value: T,
    pub size: u16,
    pub fits: bool,
    pub engravings: u32,
}

/// Hundredths of a millimetre, rounded down (with room for float noise: 1.31 stays 131).
pub fn grid(mm: f32) -> u16 {
    let h = (f64::from(mm) * 100.0 + 1e-3).floor();
    if h.is_finite() {
        h.clamp(1.0, f64::from(u16::MAX)) as u16
    } else {
        1
    }
}

/// Millimetres of a size in hundredths.
pub fn mm_of(size: u16) -> f32 {
    f32::from(size) / 100.0
}

/// The largest size from `min_mm` to `max_mm` (both on the 0.01 mm grid, rounded down) at which
/// `attempt` fits (module comment). `attempt` engraves at a staff space in millimetres and
/// judges the result.
pub fn search<T>(max_mm: f32, min_mm: f32, mut attempt: impl FnMut(f32) -> (T, Verdict)) -> Found<T> {
    let hi = grid(max_mm);
    let lo = grid(min_mm).min(hi);
    let (value, verdict) = attempt(mm_of(hi));
    let mut engravings = 1;
    if verdict.fits {
        return Found { value, size: hi, fits: true, engravings };
    }
    // The smallest size judged short, and the largest judged to fit.
    let mut fail = (hi, value, verdict);
    let mut fit: Option<(u16, T)> = None;
    while engravings < MAX_ENGRAVINGS {
        let s = match &fit {
            Some((f, _)) => {
                if fail.0 - f <= GAP {
                    break;
                }
                let s = ((u32::from(*f) + u32::from(fail.0)) / 2) as u16;
                if s <= *f {
                    break;
                }
                s
            }
            None => {
                if fail.0 <= lo {
                    break;
                }
                let factor = if fail.2.factor.is_finite() { fail.2.factor.clamp(0.0, 1.0) } else { 1.0 };
                let estimate = (ESTIMATE_MARGIN * f32::from(fail.0) * factor).floor();
                (estimate.max(0.0) as u16).clamp(lo, fail.0 - 1)
            }
        };
        let (value, verdict) = attempt(mm_of(s));
        engravings += 1;
        let above_fit = fit.as_ref().is_none_or(|(f, _)| s > *f);
        if verdict.fits && above_fit {
            fit = Some((s, value));
        } else if !verdict.fits && above_fit && s < fail.0 {
            fail = (s, value, verdict);
        }
    }
    match fit {
        Some((size, value)) => Found { value, size, fits: true, engravings },
        None if fail.0 == lo => Found { value: fail.1, size: lo, fits: false, engravings },
        None => {
            let (value, verdict) = attempt(mm_of(lo));
            Found { value, size: lo, fits: verdict.fits, engravings: engravings + 1 }
        }
    }
}

/// The warning `layout.fit` for an engraving at `mm` that does not fit: the page with the
/// largest shortfall, in millimetres of paper. `None` when nothing is short.
pub fn warning(short: &[PageShort], wide: &[LineShort], mm: f32) -> Option<crate::Error> {
    let tall = short.iter().map(|p| (p.short_sp * mm, p.page, false));
    let wider = wide.iter().map(|l| (l.excess_sp * mm, l.page, true));
    let (by, page, width) = tall.chain(wider).max_by(|a, b| a.0.total_cmp(&b.0))?;
    let what = if width {
        format!("a system on this page is {by:.1} mm wider than its line")
    } else {
        format!("the system on this page is {by:.1} mm taller than the page")
    };
    let message = format!("the score does not fit its paper even at a staff space of {mm:.2} mm, the smallest the fit takes: {what}");
    Some(crate::Error::new("layout.fit", message).at(format!("page {}", page + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A synthetic score that fits from `limit` hundredths down: short by what the size is
    /// above it, on one page of 100 sp.
    fn monotone(limit: u16) -> impl FnMut(f32) -> (u16, Verdict) {
        move |mm| {
            let s = grid(mm);
            let short: Vec<PageShort> = (s > limit)
                .then(|| PageShort { page: 0, short_sp: 100.0 * (f32::from(s) / f32::from(limit) - 1.0), room_sp: 100.0 })
                .into_iter()
                .collect();
            (s, Verdict::of(&short, &[]))
        }
    }

    /// Runs a search and records every size it tried.
    fn run(max: f32, min: f32, mut f: impl FnMut(f32) -> (u16, Verdict)) -> (Found<u16>, Vec<u16>) {
        let tried = RefCell::new(Vec::new());
        let found = search(max, min, |mm| {
            tried.borrow_mut().push(grid(mm));
            f(mm)
        });
        (found, tried.into_inner())
    }

    #[test]
    fn the_grid_keeps_float_noise() {
        assert_eq!(grid(1.31), 131);
        assert_eq!(grid(1.75), 175);
        assert_eq!(grid(1.2347), 123);
        assert_eq!(grid(3.0), 300);
        assert_eq!(mm_of(175), 1.75);
        assert_eq!(mm_of(grid(1.31)), 1.31);
    }

    #[test]
    fn fitting_at_the_set_size_takes_one_engraving() {
        let (found, tried) = run(1.75, FIT_MIN_MM, monotone(196));
        assert_eq!((found.size, found.fits, found.engravings), (175, true, 1));
        assert_eq!(tried, vec![175]);
    }

    #[test]
    fn ends_on_a_verified_fit_within_the_gap() {
        for limit in [124u16, 130, 140, 151, 163, 170, 174] {
            let (found, tried) = run(1.75, FIT_MIN_MM, monotone(limit));
            assert!(found.fits && found.size <= limit, "{limit}: {found:?} {tried:?}");
            assert!(limit - found.size <= GAP, "{limit}: {found:?} {tried:?}");
            assert!(found.engravings <= MAX_ENGRAVINGS && found.engravings as usize == tried.len(), "{limit}: {tried:?}");
            assert!(tried.iter().all(|&s| (123..=175).contains(&s)), "{limit}: {tried:?}");
            // The value taken is the engraving at the size reported.
            assert_eq!(found.value, found.size);
        }
    }

    #[test]
    fn never_below_the_floor() {
        // Fits only at 1.0 mm: the floor is engraved once more at most, and reported short.
        let (found, tried) = run(1.75, FIT_MIN_MM, monotone(100));
        assert_eq!((found.size, found.fits), (123, false), "{tried:?}");
        assert!(tried.iter().all(|&s| (123..=175).contains(&s)), "{tried:?}");
        assert!(found.engravings <= MAX_ENGRAVINGS + 1);
        assert_eq!(tried.iter().filter(|&&s| s == 123).count(), 1, "{tried:?}");
        // A set size below the floor is its own floor: one engraving, never larger.
        let (found, tried) = run(1.1, FIT_MIN_MM, monotone(100));
        assert_eq!((found.size, found.fits, tried), (110, false, vec![110]));
    }

    #[test]
    fn a_bad_estimate_still_reaches_the_floor() {
        // Claims to be nearly fitting at every size: the estimate steps down a little each time,
        // so the search runs out of engravings and tries the floor last.
        let (found, tried) = run(1.75, FIT_MIN_MM, |mm| {
            let s = grid(mm);
            (s, Verdict::of(&[PageShort { page: 0, short_sp: 0.01, room_sp: 100.0 }], &[]))
        });
        assert_eq!((found.size, found.fits, found.engravings), (123, false, MAX_ENGRAVINGS + 1), "{tried:?}");
        assert_eq!(tried.last(), Some(&123));
        // The floor may fit after all: then the result says so.
        let (found, _) = run(1.75, FIT_MIN_MM, |mm| {
            let s = grid(mm);
            let short: Vec<PageShort> = (s > 123).then_some(PageShort { page: 0, short_sp: 0.01, room_sp: 100.0 }).into_iter().collect();
            (s, Verdict::of(&short, &[]))
        });
        assert_eq!((found.size, found.fits), (123, true));
    }

    #[test]
    fn a_jittering_score_returns_a_size_that_fitted() {
        // Fits at 150 and below, except at 147 and 148 (breaks jitter), and at 160 to 162.
        let fits = |s: u16| (s <= 150 && s != 147 && s != 148) || (160..=162).contains(&s);
        let (found, tried) = run(1.75, FIT_MIN_MM, |mm| {
            let s = grid(mm);
            let short: Vec<PageShort> =
                (!fits(s)).then_some(PageShort { page: 0, short_sp: 5.0, room_sp: 100.0 }).into_iter().collect();
            (s, Verdict::of(&short, &[]))
        });
        assert!(found.fits && fits(found.size), "{found:?} {tried:?}");
        assert!(tried.contains(&found.size));
        assert!(found.engravings <= MAX_ENGRAVINGS);
    }

    #[test]
    fn wide_lines_count_too() {
        // One bar 20 % too wide at 1.75: the size goes down until it fits the line.
        let (found, tried) = run(1.75, FIT_MIN_MM, |mm| {
            let s = grid(mm);
            let target = 100.0 * 175.0 / f32::from(s);
            let wide: Vec<LineShort> =
                (target < 120.0).then_some(LineShort { system: 0, page: 0, excess_sp: 120.0 - target, target_sp: target }).into_iter().collect();
            (s, Verdict::of(&[], &wide))
        });
        assert!(found.fits && (143..=146).contains(&found.size), "{found:?} {tried:?}");
    }

    #[test]
    fn the_warning_names_the_worst_page() {
        let short = [PageShort { page: 0, short_sp: 2.0, room_sp: 100.0 }, PageShort { page: 3, short_sp: 10.0, room_sp: 100.0 }];
        let wide = [LineShort { system: 1, page: 1, excess_sp: 4.0, target_sp: 90.0 }];
        let w = warning(&short, &wide, 1.23).unwrap();
        assert_eq!((w.code, w.at.as_deref()), ("layout.fit", Some("page 4")));
        assert!(w.message.contains("1.23 mm") && w.message.contains("12.3 mm taller"), "{}", w.message);
        let w = warning(&[], &wide, 1.5).unwrap();
        assert!(w.at.as_deref() == Some("page 2") && w.message.contains("6.0 mm wider"), "{w:?}");
        assert!(warning(&[], &[], 1.5).is_none());
    }
}
