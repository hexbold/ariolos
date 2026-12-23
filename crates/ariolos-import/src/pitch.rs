//! Spelled pitches and transposition: MIDI keys, interval transposition, tonics on the line
//! of fifths, key names, the fallback spelling and the conversion to the model's pitch.

use ariolos_score::model::{Alter, Pitch, Step};

use crate::failure::{bail, FailureCode};

/// A spelled pitch `{step, alter, octave}`: alter in halves (-4..4 = -2..2 semitones), octave
/// scientific (c' = 4) and unbounded until it enters the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spelled {
    pub step: Step,
    pub halves: i8,
    pub octave: i64,
}

const STEPS: [Step; 7] = [
    Step::C,
    Step::D,
    Step::E,
    Step::F,
    Step::G,
    Step::A,
    Step::B,
];

fn too_large() -> ! {
    bail(FailureCode::TooLarge, "a number in the file is too large")
}

fn to_i64(v: i128) -> i64 {
    i64::try_from(v).unwrap_or_else(|_| too_large())
}

fn index(step: Step) -> i64 {
    match step {
        Step::C => 0,
        Step::D => 1,
        Step::E => 2,
        Step::F => 3,
        Step::G => 4,
        Step::A => 5,
        Step::B => 6,
    }
}

/// Semitones of a natural step above C.
pub fn nat(step: Step) -> i64 {
    match step {
        Step::C => 0,
        Step::D => 2,
        Step::E => 4,
        Step::F => 5,
        Step::G => 7,
        Step::A => 9,
        Step::B => 11,
    }
}

/// Twice `12 * (octave + 1) + nat + alter`, exact.
fn twice_value(p: &Spelled) -> i128 {
    24 * (i128::from(p.octave) + 1) + 2 * i128::from(nat(p.step)) + i128::from(p.halves)
}

/// `round(x / 2)` half to even.
fn half_round_even(twice: i128) -> i128 {
    let floor = twice.div_euclid(2);
    if twice.rem_euclid(2) == 0 || floor % 2 == 0 {
        floor
    } else {
        floor + 1
    }
}

/// The MIDI key: `round(12 * (octave + 1) + nat + alter)`, half to even.
pub fn pitch_key(p: &Spelled) -> i64 {
    to_i64(half_round_even(twice_value(p)))
}

/// `alter - round(alter)` in halves (-1, 0 or 1): the quarter-tone part a transposition keeps.
pub fn quarter_part(halves: i8) -> i8 {
    let h = i128::from(halves);
    (h - 2 * half_round_even(h)) as i8
}

/// Interval transposition keeping the spelling; `None` beyond a double sharp or flat.
pub fn transpose_pitch(p: &Spelled, diatonic: i64, chromatic: i64) -> Option<Spelled> {
    let idx = i128::from(index(p.step)) + 7 * i128::from(p.octave) + i128::from(diatonic);
    let (octave, step) = (idx.div_euclid(7), idx.rem_euclid(7));
    let target = i128::from(pitch_key(p)) + i128::from(chromatic);
    let step = STEPS[step as usize];
    let natural = 12 * (octave + 1) + i128::from(nat(step));
    let halves = 2 * (target - natural) + i128::from(quarter_part(p.halves));
    if !(-4..=4).contains(&halves) {
        return None;
    }
    Some(Spelled {
        step,
        halves: halves as i8,
        octave: to_i64(octave),
    })
}

/// The diatonic steps of a `<transpose>` without `<diatonic>` (only `<chromatic>` is
/// required): the step count nearest the interval, `round(7 * chromatic / 12)` with halves away
/// from zero, so the key moves by the fewest fifths (-2: a major second, -7: a fifth).
pub fn diatonic_of(chromatic: i64) -> i64 {
    let seven = 7 * i128::from(chromatic);
    let steps = (seven.abs() + 6) / 12 * seven.signum();
    to_i64(steps)
}

/// The transposition that spells a part written in key `fifths`: the file's interval, or
/// its enharmonic neighbour (a diatonic step more or less per twelve fifths, the same chromatic
/// distance) when the sounding key would need more than seven sharps or flats; a Bb clarinet
/// written in Gb major sounds in E major, not Fb major. A written key that is itself
/// beyond seven takes it too (G# major, `(0, 0)`, sounds as Ab major, `(1, 0)`): strict
/// notation writes no key of more than seven. No key in effect: the interval as given.
pub fn fit_transpose(fifths: Option<i64>, transpose: (i64, i64)) -> (i64, i64) {
    let (dia, chrom) = transpose;
    let Some(w) = fifths else {
        return transpose;
    };
    let f = i128::from(w) + 7 * i128::from(chrom) - 12 * i128::from(dia);
    let shift = if f > 7 {
        (f - 7 + 11) / 12
    } else if f < -7 {
        -((-7 - f + 11) / 12)
    } else {
        0
    };
    (to_i64(i128::from(dia) + shift), chrom)
}

/// The sounding key signature (fifths) of written `fifths` under the
/// transposition in effect (none: the written key), spelled by [`fit_transpose`].
pub fn sounding_fifths(fifths: i64, transpose: Option<(i64, i64)>) -> i64 {
    let (dia, chrom) = fit_transpose(Some(fifths), transpose.unwrap_or((0, 0)));
    to_i64(i128::from(fifths) + 7 * i128::from(chrom) - 12 * i128::from(dia))
}

/// Whether a transposition moves the key signature (an octave transposition does not).
pub fn moves_key(transpose: Option<(i64, i64)>) -> bool {
    transpose.is_some_and(|(dia, chrom)| 7 * i128::from(chrom) != 12 * i128::from(dia))
}

/// The tonic `(step, alter)` `i` fifths from C.
pub fn fifths_pitch(i: i64) -> (Step, i64) {
    let k = i128::from(i) + 1;
    let step = [
        Step::F,
        Step::C,
        Step::G,
        Step::D,
        Step::A,
        Step::E,
        Step::B,
    ][k.rem_euclid(7) as usize];
    (step, to_i64(k.div_euclid(7)))
}

/// `D`, `F#`, `Bb`, `Cx`, `Fbb`; other alters print the bare step.
pub fn key_name(step: Step, alter: i64) -> String {
    let sign = match alter {
        1 => "#",
        -1 => "b",
        2 => "x",
        -2 => "bb",
        _ => "",
    };
    format!("{}{}", step.letter().to_ascii_uppercase(), sign)
}

/// A sounding key spelled C C# D Eb E F F# G Ab A Bb B, keeping the quarter-tone part.
pub fn spell_default(key: i64, quarter: i8) -> Spelled {
    const SPELLING: [(Step, i8); 12] = [
        (Step::C, 0),
        (Step::C, 1),
        (Step::D, 0),
        (Step::E, -1),
        (Step::E, 0),
        (Step::F, 0),
        (Step::F, 1),
        (Step::G, 0),
        (Step::A, -1),
        (Step::A, 0),
        (Step::B, -1),
        (Step::B, 0),
    ];
    let (step, alter) = SPELLING[key.rem_euclid(12) as usize];
    Spelled {
        step,
        halves: 2 * alter + quarter,
        octave: key.div_euclid(12) - 1,
    }
}

/// The model pitch; an octave outside i8 bails `bad_file`.
pub fn to_model(p: &Spelled) -> Pitch {
    let Ok(octave) = i8::try_from(p.octave) else {
        bail(FailureCode::BadFile, "a pitch is outside the score model");
    };
    Pitch {
        step: p.step,
        alter: Alter::from_halves(p.halves)
            .unwrap_or_else(|| bail(FailureCode::BadFile, "a pitch is outside the score model")),
        octave: Some(octave),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(step: Step, halves: i8, octave: i64) -> Spelled {
        Spelled {
            step,
            halves,
            octave,
        }
    }

    #[test]
    fn keys_round_half_to_even() {
        assert_eq!(pitch_key(&sp(Step::C, 0, 4)), 60);
        assert_eq!(pitch_key(&sp(Step::B, 2, 3)), 60);
        assert_eq!(pitch_key(&sp(Step::C, 1, 4)), 60); // round(60.5)
        assert_eq!(pitch_key(&sp(Step::C, 3, 4)), 62); // round(61.5)
        assert_eq!(pitch_key(&sp(Step::C, -1, 4)), 60); // round(59.5)
        assert_eq!(pitch_key(&sp(Step::C, -3, 4)), 58); // round(58.5)
        assert_eq!(pitch_key(&sp(Step::A, 0, -1)), 9);
        assert_eq!(pitch_key(&sp(Step::C, 0, -2)), -12);
    }

    #[test]
    fn transposes_written_to_sounding_pitch() {
        // Bb clarinet: written D5 sounds C5.
        assert_eq!(
            transpose_pitch(&sp(Step::D, 0, 5), -1, -2),
            Some(sp(Step::C, 0, 5))
        );
        // Written F#4 down a major second: E4; G#4 down: F#4.
        assert_eq!(
            transpose_pitch(&sp(Step::F, 2, 4), -1, -2),
            Some(sp(Step::E, 0, 4))
        );
        assert_eq!(
            transpose_pitch(&sp(Step::G, 2, 4), -1, -2),
            Some(sp(Step::F, 2, 4))
        );
        // Written Cb4 down a major second: Bbb3.
        assert_eq!(
            transpose_pitch(&sp(Step::C, -2, 4), -1, -2),
            Some(sp(Step::B, -4, 3))
        );
        // Written Fb4 down a major second: Ebb4.
        assert_eq!(
            transpose_pitch(&sp(Step::F, -2, 4), -1, -2),
            Some(sp(Step::E, -4, 4))
        );
        // Written Cbb would need a triple flat.
        assert_eq!(transpose_pitch(&sp(Step::C, -4, 4), -1, -2), None);
        // Octave down (contrabass).
        assert_eq!(
            transpose_pitch(&sp(Step::E, 0, 3), -7, -12),
            Some(sp(Step::E, 0, 2))
        );
        // Quarter tones keep their part: c' + 1/2 up a major second is d' + 1/2.
        assert_eq!(
            transpose_pitch(&sp(Step::C, 1, 4), 1, 2),
            Some(sp(Step::D, 1, 4))
        );
        assert_eq!(
            transpose_pitch(&sp(Step::C, 3, 4), 1, 2),
            Some(sp(Step::D, 3, 4))
        );
        assert_eq!(
            transpose_pitch(&sp(Step::C, -3, 4), 0, 0),
            Some(sp(Step::C, -3, 4))
        );
        assert_eq!(quarter_part(3), -1);
        assert_eq!(quarter_part(-3), 1);
        assert_eq!(quarter_part(1), 1);
        assert_eq!(quarter_part(-4), 0);
    }

    #[test]
    fn a_missing_diatonic_is_the_nearest_step_count() {
        let got: Vec<i64> = [-14, -12, -9, -7, -3, -2, -1, 0, 1, 2, 5, 6, -6, 12]
            .into_iter()
            .map(diatonic_of)
            .collect();
        assert_eq!(got, [-8, -7, -5, -4, -2, -1, -1, 0, 1, 1, 3, 4, -4, 7]);
    }

    #[test]
    fn keys_beyond_seven_accidentals_take_the_enharmonic_interval() {
        // Bb clarinet in Gb major: Fb major (-8) becomes E major (+4), a diminished third down
        assert_eq!(fit_transpose(Some(-6), (-1, -2)), (-2, -2));
        assert_eq!(sounding_fifths(-6, Some((-1, -2))), 4);
        // chromatic only, read as diatonic 0: D major down a whole tone is C major, not Dbb
        assert_eq!(sounding_fifths(2, Some((0, -2))), 0);
        // sharp side: an A clarinet written in F# major would sound in D# major (+9), so Eb
        assert_eq!(fit_transpose(Some(6), (-2, -3)), (-1, -3));
        assert_eq!(sounding_fifths(6, Some((-2, -3))), -3);
        // seven sharps stay: an alto sax written in C# major sounds in E major
        assert_eq!(fit_transpose(Some(7), (-5, -9)), (-5, -9));
        assert_eq!(sounding_fifths(7, Some((-5, -9))), 4);
        // keys within seven, no key: the interval as given; a written key beyond seven that
        // the interval brings within seven too
        assert_eq!(fit_transpose(Some(2), (-1, -2)), (-1, -2));
        assert_eq!(fit_transpose(None, (0, -2)), (0, -2));
        assert_eq!(fit_transpose(Some(9), (0, -2)), (0, -2));
        // a written key beyond seven without transposition sounds as its enharmonic key,
        // G# major as Ab major, Fb major as E major
        assert_eq!(fit_transpose(Some(8), (0, 0)), (1, 0));
        assert_eq!(sounding_fifths(8, None), -4);
        assert_eq!(fit_transpose(Some(-8), (0, 0)), (-1, 0));
        assert_eq!(sounding_fifths(-8, None), 4);
        assert_eq!(sounding_fifths(-7, None), -7);
        // an absurd interval shifts as many steps as it needs
        assert_eq!(sounding_fifths(0, Some((0, 30))), 6);
        assert_eq!(sounding_fifths(3, None), 3);
        // Bb clarinet written in D major sounds in C major; a contrabass keeps its key
        assert_eq!(sounding_fifths(2, Some((-1, -2))), 0);
        assert_eq!(sounding_fifths(-3, Some((-7, -12))), -3);
        assert!(moves_key(Some((-1, -2))));
        assert!(!moves_key(Some((-7, -12))));
        assert!(!moves_key(None));
    }

    #[test]
    fn fifths_and_names() {
        assert_eq!(fifths_pitch(0), (Step::C, 0));
        assert_eq!(fifths_pitch(2), (Step::D, 0));
        assert_eq!(fifths_pitch(-1), (Step::F, 0));
        assert_eq!(fifths_pitch(-2), (Step::B, -1));
        assert_eq!(fifths_pitch(6), (Step::F, 1));
        assert_eq!(fifths_pitch(-9), (Step::B, -2));
        assert_eq!(key_name(Step::F, 1), "F#");
        assert_eq!(key_name(Step::B, -1), "Bb");
        assert_eq!(key_name(Step::C, 2), "Cx");
        assert_eq!(key_name(Step::F, -2), "Fbb");
        assert_eq!(key_name(Step::G, 3), "G");
    }

    #[test]
    fn default_spelling_and_model() {
        assert_eq!(spell_default(61, 0), sp(Step::C, 2, 4));
        assert_eq!(spell_default(63, -1), sp(Step::E, -3, 4));
        assert_eq!(spell_default(-1, 0), sp(Step::B, 0, -2));
        let p = to_model(&sp(Step::B, -1, 3));
        assert_eq!(p.octave, Some(3));
        assert_eq!(p.alter.halves(), -1);
        assert!(std::panic::catch_unwind(|| to_model(&sp(Step::C, 0, 200))).is_err());
    }
}
