//! Stems of unbeamed notes: length, end, attachment and thickness.
//!
//! Rules:
//! - Standard length [`STANDARD_LENGTH`] from the head nearest the stem end (Gould, "Stems";
//!   Ross). A flagged stem is as long as its flags need in the font ([`flag_need`], measured
//!   on the outlines once per font), where that is more: every flag keeps
//!   [`FLAG_HEAD_WHITE`] of white from the head, and an up-stem flag ends no lower than
//!   [`FLAG_UP_REACH`] under the head's centre, so more flags lengthen the stem and the
//!   lowest flag stays where a sixteenth's is.
//! - A stem pointing away from the staff (its nearest head on the stem side of the middle
//!   line) is shortened evenly with the head's distance from the middle line, down to
//!   [`MIN_LENGTH`] (Gould) an octave from it ([`SHORTEST_AT`]), and never below what its
//!   flags need.
//! - Notes on ledger lines: the stem reaches the middle line (Gould), except grace notes.
//! - Grace notes: the standard length at their size, not shortened.
//! - The stem attaches at the notehead's `stemUpSE` / `stemDownNW` anchor, and its thickness
//!   is the font's `stemThickness`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::font::{Anchor, Font};
use crate::notation::Dir;
use crate::scene::PathCmd;

/// Length of a stem from its head's centre, an octave (Gould, Ross).
pub const STANDARD_LENGTH: f32 = 3.5;
/// White between a flag and its head (sp, full size).
pub const FLAG_HEAD_WHITE: f32 = 0.25;
/// The lowest point of an up-stem flag reaches at most this far below its head's centre (sp):
/// where Emmentaler's sixteenth flag ends on a standard stem.
pub const FLAG_UP_REACH: f32 = 0.05;

/// Standard unbeamed length in sp for a number of flags and a direction in a font.
pub fn standard_length(font: &Font, flags: u8, dir: Dir) -> f32 {
    STANDARD_LENGTH.max(flag_need(font, flags, dir))
}

/// Least unbeamed length of a stem with `flags` in `dir`, in steps of 0.05 sp from
/// [`MIN_LENGTH`]: long enough for the font's flag ([`FLAG_HEAD_WHITE`], [`FLAG_UP_REACH`]).
/// [`MIN_LENGTH`] without flags. Measured on the outlines once per font, flag count and
/// direction.
pub fn flag_need(font: &Font, flags: u8, dir: Dir) -> f32 {
    if flags == 0 {
        return MIN_LENGTH;
    }
    /// (font name, font version, flag count, stem up) -> least stem length.
    type FlagKey = (String, String, u8, bool);
    static CACHE: OnceLock<Mutex<HashMap<FlagKey, f32>>> = OnceLock::new();
    let flags = flags.clamp(1, 5);
    let key = (font.name().to_string(), font.version().to_string(), flags, dir == Dir::Up);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(&v) = cache.lock().ok().and_then(|c| c.get(&key).copied()).as_ref() {
        return v;
    }
    let v = measure_flag_need(font, flags, dir);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, v);
    }
    v
}

fn measure_flag_need(font: &Font, flags: u8, dir: Dir) -> f32 {
    let least = MIN_LENGTH;
    let head = outline_points(&font.outline(crate::smufl::NOTEHEAD_BLACK), 0.0, 0.0);
    let code = crate::layout::columns::flag_glyph(flags, dir);
    let flag = font.outline(code);
    if head.is_empty() || flag.is_empty() {
        return least;
    }
    let (sx, _) = attachment(font, crate::smufl::NOTEHEAD_BLACK, dir, 1.0);
    for k in 0..=200 {
        let len = least + 0.05 * k as f32;
        let tip = if dir == Dir::Up { -len } else { len };
        let (fx, fy) = flag_origin(font, code, dir, sx, tip, 1.0);
        let pts = outline_points(&flag, fx, fy);
        let reach = dir == Dir::Down || pts.iter().all(|p| p.1 <= FLAG_UP_REACH + 1e-3);
        if reach && min_distance(&pts, &head) >= FLAG_HEAD_WHITE {
            return len;
        }
    }
    least + 10.0
}

/// Points along an outline (cubic curves sampled at 12 points), moved by (dx, dy).
pub fn outline_points(cmds: &[PathCmd], dx: f32, dy: f32) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut cur = (0.0, 0.0);
    for c in cmds {
        match *c {
            PathCmd::Move(x, y) | PathCmd::Line(x, y) => {
                cur = (x, y);
                out.push((x + dx, y + dy));
            }
            PathCmd::Cubic(a, b, c2, d, x, y) => {
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let u = 1.0 - t;
                    let px = u * u * u * cur.0 + 3.0 * u * u * t * a + 3.0 * u * t * t * c2 + t * t * t * x;
                    let py = u * u * u * cur.1 + 3.0 * u * u * t * b + 3.0 * u * t * t * d + t * t * t * y;
                    out.push((px + dx, py + dy));
                }
                cur = (x, y);
            }
            PathCmd::Close => {}
        }
    }
    out
}

fn min_distance(a: &[(f32, f32)], b: &[(f32, f32)]) -> f32 {
    a.iter()
        .flat_map(|p| b.iter().map(move |q| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)))
        .fold(f32::INFINITY, f32::min)
        .sqrt()
}

/// Shortest stem Gould allows for a note outside the staff.
pub const MIN_LENGTH: f32 = 2.5;
/// Staff positions from the middle line at which a stem pointing away from the staff has
/// become shortest: an octave, the distance from which a stem pointing towards the staff
/// grows to reach the middle line.
pub const SHORTEST_AT: f32 = 7.0;

/// End of an unbeamed stem as a staff position (steps, may be fractional). `near_pos` is the
/// head nearest the stem end (the top head of an up stem). `scale` is 1 for normal notes and
/// the grace size for grace notes; flag lengths come from `font`.
pub fn unbeamed_tip(font: &Font, near_pos: i32, dir: Dir, flags: u8, grace: bool, scale: f32) -> f32 {
    let standard = standard_length(font, flags, dir);
    let mut len = standard;
    let out = (dir.sign() * near_pos) as f32;
    if out > 0.0 && !grace {
        let shorter = standard - (STANDARD_LENGTH - MIN_LENGTH) * (out / SHORTEST_AT).min(1.0);
        len = shorter.max(flag_need(font, flags, dir)).max(MIN_LENGTH);
    }
    let len = len * scale;
    let tip = near_pos as f32 + dir.sign() as f32 * 2.0 * len;
    if !grace && dir.sign() as f32 * tip < 0.0 {
        0.0
    } else {
        tip
    }
}

/// Where a stem attaches to a notehead glyph drawn at x = 0, y = 0 (its centre line):
/// returns (x of the stem's centre line, y of the attachment point), scaled. Falls back to the
/// head's box edges and +-0.168 sp when the font has no anchor.
pub fn attachment(font: &Font, head_glyph: u32, dir: Dir, scale: f32) -> (f32, f32) {
    let t = stem_thickness(font) * scale;
    let width = font.bbox(head_glyph).map_or(1.18, |b| b.x1);
    match dir {
        Dir::Up => {
            let (x, y) = font.anchor(head_glyph, Anchor::StemUpSE).unwrap_or((width, -0.168));
            (x * scale - t / 2.0, y * scale)
        }
        Dir::Down => {
            let (x, y) = font.anchor(head_glyph, Anchor::StemDownNW).unwrap_or((0.0, 0.168));
            (x * scale + t / 2.0, y * scale)
        }
    }
}

/// Stem thickness from the font's engraving defaults.
pub fn stem_thickness(font: &Font) -> f32 {
    font.defaults().stem_thickness
}

/// Where a flag glyph goes: its origin for a stem whose centre line is at `stem_x` and whose
/// end is at `tip_y` (staff y). The flag's `stemUpNW` / `stemDownSW` anchor meets the stem's
/// outer corner at the end.
pub fn flag_origin(font: &Font, flag: u32, dir: Dir, stem_x: f32, tip_y: f32, scale: f32) -> (f32, f32) {
    let t = stem_thickness(font) * scale;
    let left = stem_x - t / 2.0;
    let anchor = match dir {
        Dir::Up => Anchor::StemUpNW,
        Dir::Down => Anchor::StemDownSW,
    };
    let (ax, ay) = font.anchor(flag, anchor).unwrap_or((0.0, 0.0));
    (left - ax * scale, tip_y - ay * scale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::{bravura, emmentaler};

    #[test]
    fn standard_and_shortened() {
        for f in [bravura(), emmentaler()] {
            // e'' (pos 3) with stem down: 3.5 sp = 7 steps below.
            assert_eq!(unbeamed_tip(f, 3, Dir::Down, 0, false, 1.0), -4.0);
            // a''' far above with stem up (a voice): shortened to 2.5.
            assert_eq!(unbeamed_tip(f, 12, Dir::Up, 0, false, 1.0), 17.0);
            // Half way to the octave (f'' with stem up): half the shortening.
            assert!((unbeamed_tip(f, 3, Dir::Up, 0, false, 1.0) - (3.0 + 2.0 * (3.5 - 3.0 / 7.0))).abs() < 1e-4);
            // eighth note: shortened as far as its flag allows.
            let need = flag_need(f, 1, Dir::Up);
            assert!((3.0..3.5).contains(&need), "{need}");
            assert!((unbeamed_tip(f, 12, Dir::Up, 1, false, 1.0) - (12.0 + 2.0 * need)).abs() < 1e-4);
            // c' (pos -6) with stem up reaches pos 1; a ledger note below reaches the middle line.
            assert_eq!(unbeamed_tip(f, -6, Dir::Up, 0, false, 1.0), 1.0);
            assert_eq!(unbeamed_tip(f, -10, Dir::Up, 0, false, 1.0), 0.0);
            // 32nd notes get longer stems; a down-stem eighth keeps its flag off the head even
            // when it points away from the staff.
            let l32 = standard_length(f, 3, Dir::Up);
            assert!(l32 > 3.5 && (unbeamed_tip(f, -2, Dir::Up, 3, false, 1.0) - (-2.0 + 2.0 * l32)).abs() < 1e-4);
            let l8 = standard_length(f, 1, Dir::Down);
            assert!((unbeamed_tip(f, -12, Dir::Down, 1, false, 1.0) - (-12.0 - 2.0 * l8)).abs() < 1e-4);
            assert!((unbeamed_tip(f, 3, Dir::Down, 1, false, 1.0) - (3.0 - 2.0 * l8)).abs() < 1e-4);
            // Grace notes: the standard length at their size, also above the staff (g'' with an
            // eighth flag).
            assert!((unbeamed_tip(f, -2, Dir::Up, 0, true, 0.7) - (-2.0 + 2.0 * 3.5 * 0.7)).abs() < 1e-4);
            let l8 = standard_length(f, 1, Dir::Up);
            assert!((unbeamed_tip(f, 5, Dir::Up, 1, true, 0.7) - (5.0 + 2.0 * l8 * 0.7)).abs() < 1e-4);
        }
    }

    /// Smallest distance between the ink of a flag and of the notehead it belongs to, and how
    /// far the flag's lowest point stands above the head's centre (up stems).
    fn flag_to_head(f: &Font, dir: Dir, flags: u8, len: f32) -> (f32, f32) {
        let head = outline_points(&f.outline(crate::smufl::NOTEHEAD_BLACK), 0.0, 0.0);
        let code = crate::layout::columns::flag_glyph(flags, dir);
        let (sx, _) = attachment(f, crate::smufl::NOTEHEAD_BLACK, dir, 1.0);
        let tip = if dir == Dir::Up { -len } else { len };
        let (fx, fy) = flag_origin(f, code, dir, sx, tip, 1.0);
        let flag = outline_points(&f.outline(code), fx, fy);
        let lowest = flag.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        (min_distance(&flag, &head), -lowest)
    }

    #[test]
    fn flags_clear_the_head() {
        for f in [bravura(), emmentaler()] {
            let mut lengths = Vec::new();
            for flags in 1..=5u8 {
                let down = standard_length(f, flags, Dir::Down);
                let (gap, _) = flag_to_head(f, Dir::Down, flags, down);
                assert!(gap >= FLAG_HEAD_WHITE - 0.01, "{} {flags} flags down: {gap}", f.name());
                let up = standard_length(f, flags, Dir::Up);
                let (gap, above) = flag_to_head(f, Dir::Up, flags, up);
                assert!(gap >= FLAG_HEAD_WHITE - 0.01 && -above <= FLAG_UP_REACH + 0.01, "{} {flags} flags up: {gap} {above}", f.name());
                // Never shorter than the standard, and only as much longer as the flag needs.
                for (len, dir) in [(down, Dir::Down), (up, Dir::Up)] {
                    assert!(len >= STANDARD_LENGTH - 1e-4);
                    assert!(flag_need(f, flags, dir) <= len + 1e-4);
                    if len > STANDARD_LENGTH + 1e-3 {
                        let (gap, above) = flag_to_head(f, dir, flags, len - 0.05);
                        let short = gap < FLAG_HEAD_WHITE || (dir == Dir::Up && -above > FLAG_UP_REACH);
                        assert!(short, "{} {flags} {dir:?}", f.name());
                    }
                }
                lengths.push((up, down));
            }
            eprintln!("{}: {lengths:?}", f.name());
            // Eighths and sixteenths stand on the standard stem up; more flags never shorten it.
            assert_eq!((lengths[0].0, lengths[1].0), (STANDARD_LENGTH, STANDARD_LENGTH), "{}", f.name());
            for w in lengths.windows(2) {
                assert!(w[1].0 >= w[0].0 && w[1].1 >= w[0].1, "{}: {lengths:?}", f.name());
            }
        }
    }

    #[test]
    fn anchors_from_the_font() {
        let f = crate::font::bravura();
        let (x, y) = attachment(f, crate::smufl::NOTEHEAD_BLACK, Dir::Up, 1.0);
        assert!((x - (1.18 - 0.06)).abs() < 1e-4 && (y + 0.168).abs() < 1e-4);
        let (x, y) = attachment(f, crate::smufl::NOTEHEAD_BLACK, Dir::Down, 1.0);
        assert!((x - 0.06).abs() < 1e-4 && (y - 0.168).abs() < 1e-4);
    }
}
