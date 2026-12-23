//! Percussion for MusicXML. A drum note is written as the engraver writes it
//! ([`drum_style`]): its line or space, its notehead and its playing sign. It sounds on
//! the General MIDI percussion key of its drum.

use ariolos_engrave::ir::{Drum as Instrument, Side};
use ariolos_engrave::notation::{drum_style, HeadStyle};
use ariolos_score::model::Dir;

pub type Script = (&'static str, Option<Dir>);

/// The drum whose place in the staff a drum takes. Programs that read the file map each
/// key to one place, and the muted low conga plays the key of the muted high conga.
fn placed_as(instrument: Instrument) -> Instrument {
    match instrument {
        Instrument::MuteLoConga => Instrument::MuteHiConga,
        other => other,
    }
}

/// The sign the engraver adds to a drum, as a script of the note with its side. The export
/// writes the signs it has an element for; the half-open sign is not among them.
fn technique(instrument: Instrument) -> Option<Script> {
    let (name, side) = drum_style(instrument).script?;
    let direction = match side {
        Side::Above => Some(Dir::Up),
        Side::Below => Some(Dir::Down),
        Side::Auto => None,
    };
    Some((name, direction))
}

/// The MusicXML `notehead` value of a head form.
fn notehead(head: HeadStyle) -> &'static str {
    match head {
        HeadStyle::Normal => "normal",
        HeadStyle::X => "x",
        HeadStyle::CircleX => "circle-x",
        HeadStyle::Triangle => "triangle",
        HeadStyle::Diamond => "diamond",
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Drum {
    pub name: &'static str,
    pub midi: Option<u8>,
    pub notehead: &'static str,
    pub position: i32,
    pub script: Option<Script>,
}

pub fn drum(token: &str) -> Option<Drum> {
    // LilyPond input also names a tam-tam, which has no General MIDI key and no place in
    // the engraver's table: a plain note on the middle line without a sound.
    if matches!(token, "tt" | "tamtam") {
        return Some(Drum {
            name: "tamtam",
            midi: None,
            notehead: "normal",
            position: 0,
            script: None,
        });
    }
    let instrument = Instrument::from_name(token)?;
    let place = drum_style(placed_as(instrument));
    Some(Drum {
        name: instrument.name(),
        midi: Some(instrument.midi_key()),
        notehead: notehead(place.head),
        position: place.pos,
        script: technique(instrument),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ariolos_engrave::ir::GM_DRUMS;

    #[test]
    fn import_and_export_agree_on_every_strict_name_and_sound() {
        let keys: Vec<_> = GM_DRUMS.iter().map(|(key, _)| *key).collect();
        assert_eq!(keys, (35..=81).collect::<Vec<_>>());
        let mut names = Vec::new();
        for &(key, spellings) in GM_DRUMS {
            assert!(!spellings.is_empty());
            for &(long, short) in spellings {
                names.extend([long, short]);
                let d = drum(long).unwrap();
                assert_eq!(d.name, long);
                assert_eq!(d.midi.map(i64::from), Some(key));
                assert_eq!(drum(short), Some(d));
            }
        }
        assert_eq!(names, Instrument::NAMES);
        assert!(drum("nonsense").is_none());
        let tt = drum("tt").unwrap();
        assert_eq!(
            (tt.name, tt.midi, tt.notehead, tt.position),
            ("tamtam", None, "normal", 0)
        );
        assert_eq!(drum("tamtam"), Some(tt));
    }

    #[test]
    fn every_key_has_one_place_in_the_staff() {
        for &(key, names) in GM_DRUMS {
            let first = drum(names[0].0).unwrap();
            for &(_, short) in names {
                let d = drum(short).unwrap();
                assert_eq!(d.midi.map(i64::from), Some(key));
                assert_eq!(d.position, first.position, "{short}");
                assert_eq!(d.notehead, first.notehead, "{short}");
            }
        }
    }

    #[test]
    fn drums_are_written_as_the_engraver_writes_them() {
        for &instrument in Instrument::ALL {
            let d = drum(instrument.name()).unwrap();
            let own = drum_style(instrument);
            assert_eq!(
                d.script.map(|(name, _)| name),
                own.script.map(|(name, _)| name)
            );
            if instrument != Instrument::MuteLoConga {
                assert_eq!((d.position, d.notehead), (own.pos, notehead(own.head)));
            }
        }
        let low = drum("cglm").unwrap();
        let high = drum("cghm").unwrap();
        assert_eq!((low.position, low.midi), (high.position, high.midi));
        assert_eq!(low.name, "muteloconga");
    }

    #[test]
    fn kit_preserves_playing_techniques() {
        let hit = |name| drum(name).unwrap();
        assert_eq!(hit("bd").midi, Some(36));
        assert_eq!(hit("sn").midi, Some(38));
        let hh = hit("hh");
        assert_eq!((hh.name, hh.midi, hh.notehead), ("hihat", Some(42), "x"));
        assert_eq!(hh.script, None);
        assert_eq!(hit("hhc").script, None);
        assert_eq!(hit("hho").script, Some(("open", Some(Dir::Up))));
        assert_eq!(hit("hhs").script, Some(("open", Some(Dir::Down))));
        assert_eq!(hit("hhho").midi, Some(46));
        assert_eq!(hit("trim").script, Some(("stopped", Some(Dir::Up))));
        assert_eq!(hit("trio").script, None);
    }
}
