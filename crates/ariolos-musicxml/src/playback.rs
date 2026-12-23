//! What the playback MIDI (`ariolos-midi`) plays that the MusicXML states too, defined once
//! for both so the two agree: the velocity of each dynamic mark (`<sound dynamics>`), the
//! starting tempo (`\midi { \tempo }`, else LilyPond's 60 per quarter) and the MIDI channel,
//! port and program each part plays on (`<midi-instrument>`).

use ariolos_score::model::{BlockItem, ScoreEntry, ScoreHead, Top};
use ariolos_score::Score;

use crate::timeline::{Part, Timeline};

/// Velocity without any dynamic (mezzo-forte); dynamic range scales around it.
pub const DEFAULT_LEVEL: f64 = 80.0;

/// A dynamic mark as the MIDI plays it, in velocity units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Dyn {
    Level(f64),
    /// Notes struck with the mark are this much louder than the level (velocity ratio), at most
    /// the given velocity; the level stays (`sf`, `fz` ...).
    Attack(f64, f64),
    /// Attack velocity, then a new level (`fp`, `sfp`).
    AttackThen(f64, f64),
}

/// The velocity ratio that raises the sound level by `db` decibels under the General MIDI
/// velocity law (sound level 40 log10(velocity) dB, as FluidSynth plays SoundFonts).
fn rise(db: f64) -> f64 {
    10f64.powf(db / 40.0)
}

/// The velocity `db` decibels from mezzo-forte under that law.
fn db(db: f64) -> f64 {
    (DEFAULT_LEVEL * rise(db)).min(127.0)
}

/// Levels in decibels from mezzo-forte: steps of 3 to 1.5 dB above it (velocity runs out at the
/// loud end), widening from 4 to 7 dB below it. An `sf`-type mark strikes its note 6 dB over
/// the level in force (about twice the amplitude), at most as loud as `ff`; `sff` 9 dB, at most as
/// loud as `fff`. `sfp` and `sfpp` strike at `ff`.
pub fn dynamic(name: &str) -> Option<Dyn> {
    let (p, pp, f) = (db(-8.5), db(-14.0), db(3.0));
    let (ff, fff) = (db(5.5), db(7.0));
    Some(match name {
        "ppppp" => Dyn::Level(db(-34.0)),
        "pppp" => Dyn::Level(db(-27.0)),
        "ppp" => Dyn::Level(db(-20.0)),
        "pp" | "spp" => Dyn::Level(pp),
        "p" | "sp" => Dyn::Level(p),
        "mp" => Dyn::Level(db(-4.0)),
        "mf" => Dyn::Level(DEFAULT_LEVEL),
        "f" => Dyn::Level(f),
        "ff" => Dyn::Level(ff),
        "fff" => Dyn::Level(fff),
        "ffff" => Dyn::Level(db(7.5)),
        "fffff" => Dyn::Level(127.0),
        "n" => Dyn::Level(db(-40.0)),
        "sf" | "fz" | "sfz" | "rf" | "rfz" => Dyn::Attack(rise(6.0), ff),
        "sff" | "sffz" => Dyn::Attack(rise(9.0), fff),
        "fp" => Dyn::AttackThen(f, p),
        "sfp" => Dyn::AttackThen(ff, p),
        "sfpp" => Dyn::AttackThen(ff, pp),
        "pf" => Dyn::AttackThen(p, f),
        _ => return None,
    })
}

/// The one velocity MusicXML's `<sound dynamics>` gives a mark: a level's velocity, else the
/// attack (an `sf`-type mark at its loudest, since the MIDI scales it by the level in force),
/// at the default dynamic range.
pub fn mark_velocity(name: &str) -> Option<f64> {
    Some(match dynamic(name)? {
        Dyn::Level(v) => v,
        Dyn::Attack(_, at_most) => at_most,
        Dyn::AttackThen(attack, _) => attack,
    })
}

/// LilyPond's MIDI tempo without any `\tempo`: 60 quarter notes per minute.
pub const DEFAULT_USPQ: u32 = 1_000_000;

/// `\tempo 4. = 108` inside a `\midi` block, in quarter notes per minute (a range at its
/// mean).
fn block_tempo(lily: &str) -> Option<f64> {
    let rest = lily.trim().strip_prefix("\\tempo")?;
    let (unit, bpm) = rest.split_once('=')?;
    let unit = unit.trim();
    let dots = unit.chars().rev().take_while(|c| *c == '.').count();
    let den: u32 = unit[..unit.len() - dots].trim().parse().ok()?;
    if den == 0 || !den.is_power_of_two() || den > 1024 {
        return None;
    }
    let mut q = 4.0 / f64::from(den);
    let mut add = q;
    for _ in 0..dots.min(8) {
        add /= 2.0;
        q += add;
    }
    let bpm = bpm.trim();
    let value = match bpm.split_once('-') {
        Some((a, b)) => (a.trim().parse::<f64>().ok()? + b.trim().parse::<f64>().ok()?) / 2.0,
        None => bpm.parse::<f64>().ok()?,
    };
    let qpm = value * q;
    (qpm.is_finite() && qpm > 0.0).then_some(qpm)
}

/// The starting tempo of the `\midi` block of the score the MIDI plays (the first score with
/// a `\midi` block), in quarter notes per minute.
pub fn midi_block_tempo(score: &Score) -> Option<f64> {
    for top in score.head.iter().chain(score.tail.iter()) {
        let Top::Score(s) = top else { continue };
        let mut midi = false;
        let mut tempo = None;
        for e in &s.items {
            if let ScoreEntry::Block(b) = e {
                if b.head == ScoreHead::Midi {
                    midi = true;
                    for it in &b.items {
                        if let BlockItem::Verbatim(v) = it {
                            if let Some(t) = block_tempo(&v.lily) {
                                tempo = Some(t);
                            }
                        }
                    }
                }
            }
        }
        if midi {
            return tempo;
        }
    }
    None
}

/// The tempo the MIDI starts with when no metronome mark stands at the start, in quarter
/// notes per minute.
pub fn start_tempo(score: &Score) -> f64 {
    midi_block_tempo(score).unwrap_or(60e6 / f64::from(DEFAULT_USPQ))
}

/// The drum channel (0-based; channel 10).
pub const DRUM_CHANNEL: u8 = 9;
/// The melodic channels (0-based), in the order parts take them.
pub const MELODIC: [u8; 15] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15];

/// Where the MIDI plays a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    /// 0-based; [`DRUM_CHANNEL`] for drums.
    pub channel: u8,
    /// 0-based MIDI port: parts sharing a channel play on different ports.
    pub port: u8,
    /// The starting General MIDI program, 0-based: piano (0) for a part without a known
    /// `midiInstrument`, 0 on the drum channel.
    pub program: u8,
}

/// A drum part: a drum staff, or one of its staves is one.
pub fn is_drum(tl: &Timeline, part: &Part) -> bool {
    part.drum || part.staves.iter().any(|&s| tl.staves[s].drum)
}

/// The route of every part, in part order. Melodic parts take the melodic channels in turn,
/// drums channel 10; with more melodic parts than channels, a later part shares the channel
/// of an earlier part with the same program (players without ports still play the right
/// sound), else takes the next one in turn; a part takes the lowest port its channel is free
/// on.
pub fn routes(tl: &Timeline) -> Vec<Route> {
    let melodic_count = tl.parts.iter().filter(|p| !is_drum(tl, p)).count();
    let mut taken: Vec<(u8, u8)> = Vec::new();
    let mut melodic: Vec<(u8, u8)> = Vec::new(); // (program, channel) of melodic parts so far
    let mut out = Vec::with_capacity(tl.parts.len());
    for part in &tl.parts {
        let drum = is_drum(tl, part);
        let program = part
            .midi
            .as_deref()
            .and_then(crate::gm_program)
            .map_or(0, |p| (p - 1) as u8);
        let channel = if drum {
            DRUM_CHANNEL
        } else {
            let k = melodic.len();
            let ch = if melodic_count <= MELODIC.len() || k < MELODIC.len() {
                MELODIC[k % MELODIC.len()]
            } else {
                melodic
                    .iter()
                    .find(|(p, _)| *p == program)
                    .map_or(MELODIC[k % MELODIC.len()], |(_, c)| *c)
            };
            melodic.push((program, ch));
            ch
        };
        let mut port = 0u8;
        while taken.contains(&(port, channel)) && port < u8::MAX {
            port += 1;
        }
        taken.push((port, channel));
        out.push(Route {
            channel,
            port,
            program: if drum { 0 } else { program },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_block_tempo_forms() {
        assert_eq!(block_tempo("\\tempo 4 = 120"), Some(120.0));
        assert_eq!(block_tempo("\\tempo 4. = 108"), Some(162.0));
        assert_eq!(block_tempo("\\tempo 4 = 100-120"), Some(110.0));
        assert_eq!(block_tempo("\\tempo 2 = 0"), None);
        assert_eq!(block_tempo("\\tempo \"Allegro\""), None);
        assert_eq!(block_tempo("\\tempo 3 = 60"), None);
    }

    #[test]
    fn marks_sound_at_their_level_or_attack() {
        assert_eq!(mark_velocity("mf"), Some(DEFAULT_LEVEL));
        assert_eq!(mark_velocity("p"), Some(db(-8.5)));
        assert_eq!(mark_velocity("sfz"), mark_velocity("ff"));
        assert_eq!(mark_velocity("sfp"), mark_velocity("ff"));
        assert_eq!(mark_velocity("sff"), mark_velocity("fff"));
        // 6 dB is close to twice the amplitude, which the velocity law reaches at the square
        // root of two in velocity.
        let Some(Dyn::Attack(ratio, _)) = dynamic("sf") else {
            panic!()
        };
        assert!((ratio * ratio - 2.0).abs() < 0.01);
        assert_eq!(mark_velocity("fp"), Some(db(3.0)));
        assert_eq!(mark_velocity("pf"), Some(db(-8.5)));
        assert_eq!(mark_velocity("fffff"), Some(127.0));
        assert_eq!(mark_velocity("pppppp"), None);
    }
}
