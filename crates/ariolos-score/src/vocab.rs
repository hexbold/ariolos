//! Spelling and timing helpers of the printer: english note names, octave marks, duration
//! text and the musical length of an item.

use crate::frac::Frac;
use crate::model::{Alter, Base, Dir, Duration, Item, Pitch, Step};
use crate::PrintError;

pub fn pitch_name(step: Step, alter: Alter) -> String {
    let suffix = match alter.halves() {
        0 => "",
        2 => "s",
        4 => "ss",
        -2 => "f",
        -4 => "ff",
        1 => "qs",
        -1 => "qf",
        3 => "tqs",
        _ => "tqf",
    };
    format!("{}{suffix}", step.letter())
}

/// Scientific octave (c' = 4) to LilyPond absolute octave marks.
pub fn octave_marks(octave: i8) -> String {
    let n = i32::from(octave) - 3;
    if n > 0 {
        "'".repeat(n as usize)
    } else {
        ",".repeat((-n) as usize)
    }
}

pub fn pitch_text(p: &Pitch, with_octave: bool) -> String {
    let mut s = pitch_name(p.step, p.alter);
    if let (true, Some(octave)) = (with_octave, p.octave) {
        s.push_str(&octave_marks(octave));
    }
    s
}

pub fn length_text(base: Base) -> String {
    match base {
        Base::Fraction(n) => n.to_string(),
        Base::Breve => "\\breve".to_string(),
        Base::Longa => "\\longa".to_string(),
        Base::Maxima => "\\maxima".to_string(),
    }
}

pub fn dur_text(d: &Duration) -> String {
    let mut s = length_text(d.base);
    if let Some(dots) = d.dots {
        s.push_str(&".".repeat(usize::from(dots.get())));
    }
    if let Some([n, m]) = d.scale {
        if m.get() == 1 {
            s.push_str(&format!("*{n}"));
        } else {
            s.push_str(&format!("*{n}/{m}"));
        }
    }
    s
}

/// Duration to length in whole notes; `None` on overflow.
pub fn dur_value(d: &Duration) -> Option<Frac> {
    let mut v = match d.base {
        Base::Fraction(n) => Frac::new(1, i128::from(n))?,
        Base::Breve => Frac::int(2),
        Base::Longa => Frac::int(4),
        Base::Maxima => Frac::int(8),
    };
    let dots = u32::from(d.dots.map_or(0, |d| d.get()));
    v = v.checked_mul(Frac::new((1_i128 << (dots + 1)) - 1, 1_i128 << dots)?)?;
    if let Some([n, m]) = d.scale {
        v = v.checked_mul(Frac::new(i128::from(n.get()), i128::from(m.get()))?)?;
    }
    Some(v)
}

fn sum(items: &[Item]) -> Result<Frac, PrintError> {
    let mut total = Frac::ZERO;
    for x in items {
        total = total
            .checked_add(item_length(x)?)
            .ok_or(PrintError::Overflow)?;
    }
    Ok(total)
}

/// Musical length of a bar item in whole notes (grace notes and commands take none).
pub fn item_length(it: &Item) -> Result<Frac, PrintError> {
    let timed = |d: &Duration| dur_value(d).ok_or(PrintError::Overflow);
    match it {
        Item::Note(n) => timed(&n.dur),
        Item::Rest(r) => timed(&r.dur),
        Item::Mrest(r) | Item::Skip(r) => timed(&r.dur),
        Item::Chord(c) => timed(&c.dur),
        Item::Tuplet(t) => {
            let inner = sum(&t.items)?;
            let ratio = Frac::new(i128::from(t.ratio[1].get()), i128::from(t.ratio[0].get()))
                .ok_or(PrintError::Overflow)?;
            inner.checked_mul(ratio).ok_or(PrintError::Overflow)
        }
        Item::AfterGrace(a) => item_length(&a.main),
        Item::Repeat(r) if r.kind == "tremolo" => item_length(&r.music)?
            .checked_mul(Frac::int(i128::from(r.count.unwrap_or(1))))
            .ok_or(PrintError::Overflow),
        Item::Seq(g) => sum(&g.items),
        Item::Sim(g) => {
            let mut longest = Frac::ZERO;
            for x in &g.items {
                longest = longest.max(item_length(x)?);
            }
            Ok(longest)
        }
        _ => Ok(Frac::ZERO),
    }
}

/// Item types that sound for their own duration.
pub fn is_timed(it: &Item) -> bool {
    matches!(
        it,
        Item::Note(_) | Item::Chord(_) | Item::Rest(_) | Item::Mrest(_) | Item::Skip(_)
    )
}

/// Script abbreviation for an articulation name (`staccato` is `.`).
pub fn abbreviation_for(name: &str) -> Option<&'static str> {
    Some(match name {
        "staccato" => ".",
        "accent" => ">",
        "tenuto" => "-",
        "marcato" => "^",
        "stopped" => "+",
        "staccatissimo" => "!",
        "portato" => "_",
        _ => return None,
    })
}

/// A finger change written after a note: `\finger "4-5"` with an optional direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerPost {
    /// `^` is `Up`, `_` is `Down`; `-` and no mark are `None`.
    pub dir: Option<Dir>,
    /// Written with the `-` direction mark (`-\finger "4-5"`).
    pub dash: bool,
    /// The digits 0 to 9, one to five of them.
    pub fingers: Vec<u8>,
    /// Quoted without spaces around the hyphens (a bare integer is compact).
    pub compact: bool,
}

impl FingerPost {
    /// The taught form: compact, two different fingers 1 to 5, no `-\finger`.
    pub fn is_v1(&self) -> bool {
        self.compact
            && !self.dash
            && self.fingers.len() == 2
            && self.fingers[0] != self.fingers[1]
            && self.fingers.iter().all(|f| (1..=5).contains(f))
    }
}

/// Whether a post-event as the parser keeps it is `\finger` or `\rightHandFinger` with its
/// argument, with or without a direction; `\fingerA` (a variable) or `\finger-a` (another
/// identifier) is not one.
pub fn is_finger_function(lily: &str) -> bool {
    let body = lily.strip_prefix(['^', '_', '-']).unwrap_or(lily);
    let body = body.trim_start();
    let name_goes_on = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic());
    ["\\finger", "\\rightHandFinger"].iter().any(|f| {
        body.strip_prefix(f).is_some_and(|arg| {
            let joined = arg.strip_prefix(['-', '_']).is_some_and(name_goes_on);
            !(arg.is_empty() || name_goes_on(arg) || joined)
        })
    })
}

/// Reads `[^_-]?\s*\finger\s*<arg>` where `<arg>` is a quoted string of one to five
/// single digits joined by `-` (spaces around a `-` allowed) or a bare one-digit integer.
/// Anything else (markup, Scheme, other text, `\rightHandFinger`) is `None`.
pub fn finger_post(lily: &str) -> Option<FingerPost> {
    let t = lily.trim();
    let (dir, dash, rest) = match t.chars().next()? {
        '^' => (Some(Dir::Up), false, &t[1..]),
        '_' => (Some(Dir::Down), false, &t[1..]),
        '-' => (None, true, &t[1..]),
        _ => (None, false, t),
    };
    let rest = rest.trim_start().strip_prefix("\\finger")?;
    let arg = rest.trim();
    let glued = |c: char| c == '"' || c.is_ascii_digit();
    if !(rest.starts_with(char::is_whitespace) || rest.starts_with(glued)) {
        return None;
    }
    let (fingers, compact) = if let Some(inner) = arg.strip_prefix('"') {
        let inner = inner.strip_suffix('"')?;
        if inner.contains(['"', '\\']) || inner != inner.trim() {
            return None;
        }
        let mut fingers = Vec::new();
        let mut compact = true;
        for part in inner.split('-') {
            let digits = part.trim();
            if digits.len() != part.len() {
                compact = false;
            }
            fingers.push(single_digit(digits)?);
        }
        if fingers.len() > 5 {
            return None;
        }
        (fingers, compact)
    } else {
        (vec![single_digit(arg)?], true)
    };
    Some(FingerPost {
        dir,
        dash,
        fingers,
        compact,
    })
}

fn single_digit(s: &str) -> Option<u8> {
    match s.as_bytes() {
        [b @ b'0'..=b'9'] => Some(b - b'0'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Dots, Duration};
    use std::num::NonZeroU32;

    fn dur(base: u8, dots: u8) -> Duration {
        Duration {
            base: Base::Fraction(base),
            dots: Dots::new(dots),
            scale: None,
        }
    }

    #[test]
    fn spells_pitches_and_octaves() {
        let c = Pitch {
            step: Step::C,
            alter: Alter::from_halves(0).unwrap(),
            octave: Some(4),
        };
        assert_eq!(pitch_text(&c, true), "c'");
        let low = Pitch {
            step: Step::B,
            alter: Alter::from_halves(-2).unwrap(),
            octave: Some(1),
        };
        assert_eq!(pitch_text(&low, true), "bf,,");
        assert_eq!(pitch_text(&low, false), "bf");
        let quarter = Pitch {
            step: Step::E,
            alter: Alter::from_halves(-3).unwrap(),
            octave: None,
        };
        assert_eq!(pitch_text(&quarter, true), "etqf");
    }

    #[test]
    fn durations_text_and_value() {
        assert_eq!(dur_text(&dur(4, 2)), "4..");
        assert_eq!(dur_value(&dur(4, 1)), Frac::new(3, 8));
        let scaled = Duration {
            scale: Some([NonZeroU32::new(2).unwrap(), NonZeroU32::new(3).unwrap()]),
            ..dur(2, 0)
        };
        assert_eq!(dur_text(&scaled), "2*2/3");
        assert_eq!(dur_value(&scaled), Frac::new(1, 3));
        let whole_scaled = Duration {
            scale: Some([NonZeroU32::new(3).unwrap(), NonZeroU32::new(1).unwrap()]),
            ..dur(8, 0)
        };
        assert_eq!(dur_text(&whole_scaled), "8*3");
        let breve = Duration {
            base: Base::Breve,
            dots: None,
            scale: None,
        };
        assert_eq!(dur_text(&breve), "\\breve");
        assert_eq!(dur_value(&breve), Some(Frac::int(2)));
    }

    #[test]
    fn finger_functions_with_any_direction_and_no_others() {
        for s in [
            "\\finger \"4-5\"",
            "\\finger3",
            "^\\finger \\markup { 4 }",
            "_ \\finger \"a-b\"",
            "-\\rightHandFinger #2",
        ] {
            assert!(is_finger_function(s), "{s}");
        }
        for s in [
            "\\fingerA",
            "^\\finger-a",
            "\\finger",
            "\\parenthesize -.",
            "-3",
        ] {
            assert!(!is_finger_function(s), "{s}");
        }
    }

    /// Direction, dash, fingers, compact, v1.
    type Read = (Option<Dir>, bool, Vec<u8>, bool, bool);

    fn fp(s: &str) -> Option<Read> {
        finger_post(s).map(|f| (f.dir, f.dash, f.fingers.clone(), f.compact, f.is_v1()))
    }

    #[test]
    fn finger_post_reads_the_spellings() {
        let up = Some(Dir::Up);
        let down = Some(Dir::Down);
        // v1
        assert_eq!(
            fp("\\finger \"4-5\""),
            Some((None, false, vec![4, 5], true, true))
        );
        assert_eq!(
            fp("^\\finger \"4-5\""),
            Some((up, false, vec![4, 5], true, true))
        );
        assert_eq!(
            fp("_\\finger \"1-2\""),
            Some((down, false, vec![1, 2], true, true))
        );
        assert_eq!(
            fp("^ \\finger \"4-5\""),
            Some((up, false, vec![4, 5], true, true))
        );
        assert_eq!(
            fp("\\finger\"4-5\""),
            Some((None, false, vec![4, 5], true, true))
        );
        assert_eq!(
            fp("\\finger  \"5-1\" "),
            Some((None, false, vec![5, 1], true, true))
        );
        // later, still read
        assert_eq!(
            fp("-\\finger \"4-5\""),
            Some((None, true, vec![4, 5], true, false))
        );
        assert_eq!(fp("\\finger 3"), Some((None, false, vec![3], true, false)));
        assert_eq!(fp("\\finger3"), Some((None, false, vec![3], true, false)));
        assert_eq!(fp("^\\finger3"), Some((up, false, vec![3], true, false)));
        assert_eq!(
            fp("\\finger \"3\""),
            Some((None, false, vec![3], true, false))
        );
        assert_eq!(
            fp("\\finger \"1-2-3\""),
            Some((None, false, vec![1, 2, 3], true, false))
        );
        assert_eq!(
            fp("\\finger \"1-2-3-4-5\""),
            Some((None, false, vec![1, 2, 3, 4, 5], true, false))
        );
        assert_eq!(
            fp("\\finger \"4-4\""),
            Some((None, false, vec![4, 4], true, false))
        );
        assert_eq!(
            fp("\\finger \"0-6\""),
            Some((None, false, vec![0, 6], true, false))
        );
        assert_eq!(
            fp("\\finger \"8-9\""),
            Some((None, false, vec![8, 9], true, false))
        );
        assert_eq!(
            fp("\\finger \"2 - 3\""),
            Some((None, false, vec![2, 3], false, false))
        );
        assert_eq!(
            fp("\\finger \"2 -3\""),
            Some((None, false, vec![2, 3], false, false))
        );
    }

    #[test]
    fn finger_post_refuses_the_rest() {
        for s in [
            "\\finger \"4~5\"",
            "\\finger \"4--5\"",
            "\\finger \"-4\"",
            "\\finger \"4-\"",
            "\\finger \"a-b\"",
            "\\finger \"12-3\"",
            "\\finger \"1-2-3-4-5-1\"",
            "\\finger \" 4-5\"",
            "\\finger \"4-5 \"",
            "\\finger \"\"",
            "\\finger 16",
            "\\finger16",
            "\\finger",
            "\\finger \\markup { 4 }",
            "\\finger \\tied-lyric \"4~3\"",
            "\\finger #\"4-5\"",
            "\\fingerA \"4-5\"",
            "\\rightHandFinger \"4-5\"",
            "\\finger \"4-5\" ~",
            "x\\finger \"4-5\"",
        ] {
            assert_eq!(finger_post(s), None, "{s}");
        }
    }
}
