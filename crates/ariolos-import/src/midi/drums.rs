//! Drums: which sources are percussion, the GM key to drum token map (through
//! `crate::tables::drum_token`), the drum voice of a key, and drum durations.
//!
//! - **Percussion** ([`percussion_of`]), first rule that applies to a (port, channel): a bank
//!   select MSB 120 (GM2) or 127/126 (XG drum or SFX kit) before the channel's first note; the
//!   GS "use for rhythm part" message (which can also turn channel 10 into a normal part);
//!   channel 10; else the detector: a drum word in the track's (or the channel's) name
//!   (`tables::names_drums`) and at least 90 % of its keys in 35-81, unless the program is a
//!   pitched percussion sound (chromatic percussion, timpani) or the instrument name meta
//!   names a pitched instrument of the catalogue (LilyPond's `bassDrum:` staff played as
//!   `acoustic grand`), reported `percussion_guessed`.
//! - **Tokens**: the GM percussion key's LilyPond drum name; an unmapped key has none
//!   (`percussion_unmapped`).
//! - **Voices**: hands up (voice 1), feet down (voice 2: the bass drums 35 and 36, the pedal
//!   hi-hat 44), two voices on one drum staff.
//! - **Durations** ([`lengths`]): a drum note lasts until the next later onset of its voice
//!   in its part, at most a beat (a quarter); the last note of a voice a beat. The file's own
//!   lengths are ignored (drum machines write arbitrary ones, zero-length notes included);
//!   S8 and S12 then quantize and write these lengths.

use super::model::{Conductor, PercSource, RhythmSource, SourceKey, SrcNote};
use super::tables;

/// The GM percussion keys (Acoustic Bass Drum to Open Triangle).
pub(crate) const GM_KEYS: std::ops::RangeInclusive<u8> = 35..=81;

/// Share of a source's keys in [`GM_KEYS`] the detector needs, millionths.
const DETECTOR_SHARE_MICRO: u64 = 900_000;

/// What the percussion detector reads of a source besides its declarations.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Hints<'a> {
    /// The track's or the channel's name.
    pub name: Option<&'a str>,
    /// The instrument (else program) name meta.
    pub instrument: Option<&'a str>,
    /// The source's program.
    pub program: Option<u8>,
    /// A program change on the channel selected bank MSB 126 (an XG SFX kit, not a drum kit).
    pub xg_sfx: bool,
}

/// Why the source `key` is percussion, or `None` (module comment); `keys` are the keys of its
/// notes.
pub(crate) fn percussion_of(
    c: &Conductor,
    key: SourceKey,
    hints: Hints<'_>,
    keys: &[u8],
) -> Option<PercSource> {
    let Hints {
        name,
        instrument,
        program,
        xg_sfx,
    } = hints;
    let declared = c
        .rhythm_channels
        .iter()
        .filter(|r| r.port == key.port && r.ch == key.ch);
    let mut gs: Option<bool> = None;
    for r in declared {
        match r.source {
            RhythmSource::Gm2Bank => return Some(PercSource::Gm2Bank),
            RhythmSource::XgBank => {
                return Some(if xg_sfx {
                    PercSource::XgSfxKit
                } else {
                    PercSource::XgDrumKit
                });
            }
            RhythmSource::GsSysex => gs = Some(r.percussion),
        }
    }
    match gs {
        Some(true) => return Some(PercSource::GsRhythm),
        Some(false) => return None,
        None => {}
    }
    if key.ch == 9 {
        return Some(PercSource::Channel10);
    }
    let pitched_program = program.is_some_and(|p| matches!(p, 8..=15 | 47))
        || instrument
            .is_some_and(|i| crate::catalogue::program_of(&i.trim().to_lowercase()).is_some());
    let named = name.is_some_and(tables::names_drums);
    let in_range = keys.iter().filter(|k| GM_KEYS.contains(k)).count() as u64;
    let share_ok =
        !keys.is_empty() && in_range * 1_000_000 >= DETECTOR_SHARE_MICRO * keys.len() as u64;
    (named && share_ok && !pitched_program).then_some(PercSource::Guessed)
}

/// The LilyPond drum name of a GM percussion key; `None` for an unmapped key.
pub(crate) fn token(key: u8) -> Option<&'static str> {
    crate::tables::drum_token(i64::from(key))
}

/// The drum voice of a key: 2 for the feet (bass drums, pedal hi-hat), else 1.
pub(crate) fn voice(key: u8) -> u8 {
    match key {
        35 | 36 | 44 => 2,
        _ => 1,
    }
}

/// The end tick of each drum note of one part (module comment), in the order of `notes`.
/// Linear after sorting.
pub(crate) fn lengths(notes: &[SrcNote], ppq: u32) -> Vec<u64> {
    let beat = u64::from(ppq.max(1));
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&i| (voice(notes[i].key), notes[i].on, i));
    let mut ends = vec![0u64; notes.len()];
    let mut start = 0;
    while start < order.len() {
        // one run of equal (voice, onset)
        let (v, on) = (voice(notes[order[start]].key), notes[order[start]].on);
        let mut end = start;
        while end < order.len() && (voice(notes[order[end]].key), notes[order[end]].on) == (v, on) {
            end += 1;
        }
        let next = order
            .get(end)
            .filter(|&&i| voice(notes[i].key) == v)
            .map(|&i| notes[i].on);
        let len = next.map_or(beat, |n| (n - on).min(beat));
        for &i in &order[start..end] {
            ends[i] = on.saturating_add(len);
        }
        start = end;
    }
    ends
}

#[cfg(test)]
mod tests {
    use super::super::model::RhythmChannel;
    use super::*;

    fn key(ch: u8) -> SourceKey {
        SourceKey {
            track: 1,
            port: 0,
            ch,
        }
    }

    fn note(id: u32, key: u8, on: u64, off: u64) -> SrcNote {
        SrcNote {
            id,
            track: 1,
            port: 0,
            ch: 9,
            key,
            vel: 90,
            on,
            off,
        }
    }

    #[test]
    fn channel_ten_and_declared_kits() {
        let mut c = Conductor::new(480, 1);
        assert_eq!(
            percussion_of(&c, key(9), Hints::default(), &[36]),
            Some(PercSource::Channel10)
        );
        assert_eq!(percussion_of(&c, key(0), Hints::default(), &[36]), None);
        c.rhythm_channels.push(RhythmChannel {
            port: 0,
            ch: 1,
            source: RhythmSource::Gm2Bank,
            percussion: true,
        });
        c.rhythm_channels.push(RhythmChannel {
            port: 0,
            ch: 2,
            source: RhythmSource::XgBank,
            percussion: true,
        });
        c.rhythm_channels.push(RhythmChannel {
            port: 0,
            ch: 3,
            source: RhythmSource::XgBank,
            percussion: true,
        });
        c.rhythm_channels.push(RhythmChannel {
            port: 0,
            ch: 4,
            source: RhythmSource::GsSysex,
            percussion: true,
        });
        // GS "use for rhythm part" = off on channel 10: a normal part
        c.rhythm_channels.push(RhythmChannel {
            port: 0,
            ch: 9,
            source: RhythmSource::GsSysex,
            percussion: false,
        });
        assert_eq!(
            percussion_of(&c, key(1), Hints::default(), &[60]),
            Some(PercSource::Gm2Bank)
        );
        assert_eq!(
            percussion_of(&c, key(2), Hints::default(), &[60]),
            Some(PercSource::XgDrumKit)
        );
        let sfx = Hints {
            xg_sfx: true,
            ..Hints::default()
        };
        assert_eq!(
            percussion_of(&c, key(3), sfx, &[60]),
            Some(PercSource::XgSfxKit)
        );
        assert_eq!(
            percussion_of(&c, key(4), Hints::default(), &[60]),
            Some(PercSource::GsRhythm)
        );
        assert_eq!(percussion_of(&c, key(9), Hints::default(), &[36]), None);
        // another port's channel 10 stays percussion
        let other = SourceKey {
            track: 1,
            port: 1,
            ch: 9,
        };
        assert_eq!(
            percussion_of(&c, other, Hints::default(), &[36]),
            Some(PercSource::Channel10)
        );
    }

    #[test]
    fn the_detector_needs_a_drum_name_and_drum_keys() {
        let c = Conductor::new(480, 1);
        let kit = [36, 38, 42, 42, 36, 38, 42, 46, 49, 42];
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Drums"),
                    program: Some(0),
                    ..Hints::default()
                },
                &kit
            ),
            Some(PercSource::Guessed)
        );
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Piano"),
                    program: Some(0),
                    ..Hints::default()
                },
                &kit
            ),
            None
        );
        assert_eq!(percussion_of(&c, key(0), Hints::default(), &kit), None);
        // keys outside 35-81: a melody
        let low = [24, 26, 28, 29, 31, 33, 35, 36, 38, 40];
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Drums"),
                    program: None,
                    ..Hints::default()
                },
                &low
            ),
            None
        );
        // exactly 90 % in range is enough
        let nine = [36, 38, 42, 42, 36, 38, 42, 46, 49, 20];
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Kit"),
                    program: None,
                    ..Hints::default()
                },
                &nine
            ),
            Some(PercSource::Guessed)
        );
        // a pitched percussion program named "Percussion"
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Percussion"),
                    program: Some(9),
                    ..Hints::default()
                },
                &kit
            ),
            None
        );
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Percussion"),
                    program: Some(47),
                    ..Hints::default()
                },
                &kit
            ),
            None
        );
        assert_eq!(
            percussion_of(
                &c,
                key(0),
                Hints {
                    name: Some("Drums"),
                    program: None,
                    ..Hints::default()
                },
                &[]
            ),
            None
        );
        // a pitched instrument named in the file: LilyPond's "bassDrum:" staff on a piano
        let lily = Hints {
            name: Some("bassDrum:"),
            instrument: Some("acoustic grand"),
            program: Some(0),
            xg_sfx: false,
        };
        assert_eq!(percussion_of(&c, key(1), lily, &[50, 50, 50]), None);
        let named_drums = Hints {
            instrument: Some("drums"),
            ..lily
        };
        assert_eq!(
            percussion_of(&c, key(1), named_drums, &[50, 50, 50]),
            Some(PercSource::Guessed)
        );
    }

    #[test]
    fn tokens_and_voices() {
        assert_eq!(token(36), Some("bd"));
        assert_eq!(token(38), Some("sn"));
        assert_eq!(token(42), Some("hh"));
        assert_eq!(token(34), None);
        assert_eq!(token(82), None);
        assert_eq!((voice(36), voice(35), voice(44)), (2, 2, 2));
        assert_eq!((voice(38), voice(42), voice(49)), (1, 1, 1));
    }

    #[test]
    fn lengths_run_to_the_next_onset_of_the_voice_capped_at_a_beat() {
        let ppq = 480;
        let notes = [
            note(0, 36, 0, 0),     // kick, zero length in the file
            note(1, 42, 0, 30),    // hi-hat with the kick
            note(2, 42, 240, 270), // hi-hat eighth
            note(3, 38, 480, 481), // snare
            note(4, 42, 480, 500), // hi-hat with the snare (one onset group)
            note(5, 36, 1920, 1921),
            note(6, 49, 1920, 1990),
        ];
        let ends = lengths(&notes, ppq);
        // kick: next kick at 1920, capped at a beat
        assert_eq!(ends[0], 480);
        // hands: 0 -> 240 -> 480 -> 1920 (capped)
        assert_eq!((ends[1], ends[2]), (240, 480));
        assert_eq!((ends[3], ends[4]), (960, 960));
        // the last notes of each voice: a beat
        assert_eq!((ends[5], ends[6]), (2400, 2400));
        assert!(lengths(&[], ppq).is_empty());
    }
}
