//! MuseScore instrument template ids for the sounds of a part. MuseScore chooses an
//! instrument's playback by `Instrument@id` and plays the piano for an id it does not know, so
//! every row names the id of one of MuseScore's instrument templates: an identifier of the
//! `.mscz` format, as MuseScore writes it into its own files.
//!
//! A row is keyed by the MusicXML `instrument-sound`. Clarinets and trumpets follow the part's
//! transposition. A percussion sound on a pitched staff has its percussion template without a
//! drumset; a part written with unpitched notes is a drumset instrument ([`drum_template`]).
//! A part whose General MIDI program has a sound without a row refuses the score
//! (`instrument_unmapped`); any other sound without a row leaves the part the template of its
//! program, and a part without a program is the piano ([`template`]). The `instrumentId` of a
//! part with an `instrument-sound` is that sound, also where the template is a variant (the C
//! trumpet of `brass.trumpet`, the voice of `voice.oo`): MuseScore keeps it and exports it as
//! the `instrument-sound` again.
//!
//! The playback data of an instrument follows `ariolos-midi`, not MuseScore's templates:
//! [`sustained`] decides whether MuseScore plays dynamics on a held note, and
//! [`ARTICULATIONS`] is the table MuseScore's own playback shapes note lengths and velocities
//! with. Other template data (ranges, string tunings, technique channels, glissando style)
//! is not written.

use std::borrow::Cow;

#[derive(Clone, Debug)]
pub struct Template {
    pub id: &'static str,
    /// The MusicXML sound id MuseScore stores as `instrumentId`.
    pub instrument_id: Cow<'static, str>,
}

const fn t(id: &'static str, instrument_id: &'static str) -> Template {
    Template {
        id,
        instrument_id: Cow::Borrowed(instrument_id),
    }
}

/// The template for a melodic part. With an `instrument-sound` that has a row, that row.
/// With one that has none: no template if it is the sound of the part's own program, else the
/// template the part has without it, so a free sound id never refuses a score. Without a
/// sound: the template of the program's sound, and the piano for a part without a program or
/// with the piano's, which is also what a `midiInstrument` outside General MIDI is written as.
/// `gm` is the `instrument-name`, `program` the 0-based `midi-program`, `chromatic` the part's
/// transposition in semitones, written to sounding, octaves included. A part with a sound
/// keeps it as `instrumentId`.
pub fn template(
    sound: Option<&str>,
    gm: Option<&str>,
    program: Option<u8>,
    chromatic: i32,
) -> Option<Template> {
    let Some(s) = sound else {
        return unnamed(program, chromatic);
    };
    let id = by_sound(s, chromatic).or_else(|| match own_sound(gm, program) {
        Some(own) if own == s => None,
        Some(own) => by_sound(own, chromatic),
        None => unnamed(program, chromatic).map(|t| t.id),
    })?;
    Some(Template {
        id,
        instrument_id: Cow::Owned(s.to_owned()),
    })
}

/// The template of a part that names no sound: the one of its program's sound, the piano
/// without a program or with the piano's.
fn unnamed(program: Option<u8>, chromatic: i32) -> Option<Template> {
    match program {
        None | Some(PIANO) => Some(t("piano", "keyboard.piano")),
        Some(p) => {
            let sound = gm::PROGRAMS.get(usize::from(p))?.1?;
            Some(t(by_sound(sound, chromatic)?, sound))
        }
    }
}

/// General MIDI acoustic grand piano (0-based), also the program written for an unknown name.
const PIANO: u8 = 0;

/// The GM drum kit.
pub const DRUMSET: Template = t("drumset", "drum.group.set");

/// The template for a part written with unpitched notes. `sound` is the one
/// `instrument-sound` all its score instruments carry: the part has that sound's percussion
/// template if there is one. A part without a sound whose drums (`keys`, the GM keys of its
/// score instruments) are all crash cymbals is the crash cymbal, and one whose drums are all
/// bass drums is the bass drum. Any other part is the GM drum kit.
pub fn drum_template(sound: Option<&str>, keys: &[Option<u8>]) -> Template {
    if let Some(t) = sound.and_then(percussion) {
        return t;
    }
    if sound.is_none() && !keys.is_empty() {
        if keys.iter().all(|k| matches!(k, Some(CRASH_1 | CRASH_2))) {
            return t("crash-cymbal", "metal.cymbal.crash");
        }
        if keys
            .iter()
            .all(|k| matches!(k, Some(ACOUSTIC_BASS_DRUM | BASS_DRUM_1)))
        {
            return t("bass-drum", "drum.bass-drum");
        }
    }
    DRUMSET
}

/// GM drum keys of the crash cymbals 1 and 2.
const CRASH_1: u8 = 49;
const CRASH_2: u8 = 57;
/// GM drum keys of the acoustic bass drum and bass drum 1.
const ACOUSTIC_BASS_DRUM: u8 = 35;
const BASS_DRUM_1: u8 = 36;

/// MuseScore's percussion templates, drumset instruments in MuseScore (its import of these
/// sounds writes `useDrumset` even on a five-line staff).
fn percussion(sound: &str) -> Option<Template> {
    Some(match sound {
        "drum.bass-drum" => t("bass-drum", "drum.bass-drum"),
        "drum.taiko" => t("taiko", "drum.taiko"),
        "drum.tom-tom" => t("tom-toms", "drum.tom-tom"),
        "metal.cymbal.crash" => t("cymbal", "metal.cymbal.crash"),
        "wood.wood-block" => t("wood-blocks", "wood.wood-block"),
        _ => return None,
    })
}

/// The template id of an `instrument-sound`.
fn by_sound(sound: &str, chromatic: i32) -> Option<&'static str> {
    if let Some(p) = percussion(sound) {
        // On a pitched staff, as a pitched instrument without a drumset.
        return Some(p.id);
    }
    Some(match sound {
        "keyboard.piano" => "piano",
        "keyboard.piano.grand" => "grand-piano",
        "keyboard.harpsichord" => "harpsichord",
        "keyboard.celesta" => "celesta",
        "keyboard.organ" | "keyboard.organ.pipe" => "organ",
        "keyboard.organ.rotary" => "rotary-organ",
        "keyboard.accordion" => "accordion",
        "strings.violin" => "violin",
        "strings.viola" => "viola",
        "strings.cello" => "violoncello",
        "strings.contrabass" => "contrabass",
        "strings.group" => "strings",
        "pluck.harp" => "harp",
        "pluck.guitar.nylon-string" => "guitar-nylon",
        "pluck.guitar.steel-string" => "guitar-steel",
        "wind.flutes.flute" => "flute",
        "wind.flutes.flute.alto" => "alto-flute",
        "wind.flutes.flute.bass" => "bass-flute",
        "wind.flutes.flute.piccolo" => "piccolo",
        "wind.flutes.recorder" => "recorder",
        "wind.reed.oboe" => "oboe",
        "wind.reed.english-horn" => "english-horn",
        "wind.reed.bassoon" => "bassoon",
        "wind.reed.contrabassoon" => "contrabassoon",
        "wind.reed.clarinet.bass" => "bass-clarinet",
        "wind.reed.clarinet.a" => "a-clarinet",
        "wind.reed.clarinet.bflat" => "bb-clarinet",
        "wind.reed.clarinet.eflat" => "eb-clarinet",
        "wind.reed.clarinet" => match chromatic {
            0 => "c-clarinet",
            -2 => "bb-clarinet",
            -3 => "a-clarinet",
            3 => "eb-clarinet",
            -14 => "bass-clarinet",
            _ => return None,
        },
        "wind.reed.saxophone.soprano" => "soprano-saxophone",
        "wind.reed.saxophone.alto" => "alto-saxophone",
        "wind.reed.saxophone.tenor" => "tenor-saxophone",
        "wind.reed.saxophone.baritone" => "baritone-saxophone",
        "brass.french-horn" => "horn",
        "brass.group" => "brass",
        "brass.trumpet" => match chromatic {
            0 => "c-trumpet",
            -2 => "bb-trumpet",
            _ => return None,
        },
        "brass.trombone" => "trombone",
        "brass.trombone.bass" => "bass-trombone",
        "brass.tuba" => "tuba",
        "brass.helicon" => "helicon",
        "drum.timpani" => "timpani",
        "pitched-percussion.glockenspiel" => "glockenspiel",
        "pitched-percussion.xylophone" => "xylophone",
        "pitched-percussion.vibraphone" => "vibraphone",
        "pitched-percussion.marimba" => "marimba",
        "pitched-percussion.tubular-bells" => "tubular-bells",
        "voice.vocals" | "voice.aa" | "voice.oo" => "voice",
        "voice.soprano" => "soprano",
        "voice.alto" => "alto",
        "voice.tenor" => "tenor",
        "voice.bass" => "bass",
        "synth.pad.warm" => "warm-synth",
        "synth.pad" => "new-age-synth",
        "metal.bells.agogo" => "agogo-bells",
        "synth.tone.sawtooth" => "saw-synth",
        "synth.tone.square" => "square-synth",
        "keyboard.piano.electric" => "electric-piano",
        "keyboard.piano.honky-tonk" => "honky-tonk-piano",
        "keyboard.clavichord" => "clavichord",
        // The bandoneon is a concertina.
        "keyboard.concertina" | "keyboard.bandoneon" => "concertina",
        "keyboard.organ.drawbar" => "hammond-organ",
        "keyboard.organ.reed" => "reed-organ",
        "keyboard.organ.percussive" => "percussive-organ",
        "strings.fiddle" => "violin",
        "strings.group.synth" => "string-synthesizer",
        "pluck.banjo" => "banjo",
        "pluck.bass.acoustic" => "acoustic-bass",
        "pluck.bass.fretless" => "fretless-electric-bass",
        "pluck.bass.electric" => "electric-bass",
        "pluck.guitar.electric" => "electric-guitar",
        "pluck.bass.synth" => "bass-synthesizer",
        "pluck.koto" => "koto",
        "pluck.shamisen" => "shamisen",
        "pluck.sitar" => "sitar",
        "pitched-percussion.kalimba" => "kalimba",
        "metal.steel-drums" => "steel-drums",
        "metal.bells.tinklebell" => "hand-bells",
        "wind.flutes.panpipes" => "pan-flute",
        "wind.flutes.shakuhachi" => "shakuhachi",
        "wind.flutes.ocarina" => "c-alto-ocarina",
        "wind.flutes.whistle" => "d-tin-whistle",
        "wind.pipes.bagpipes" => "bagpipe",
        "wind.reed.harmonica" => "harmonica",
        "wind.reed.shenai" => "shenai",
        "effect.bird.tweet" => "bird-call",
        "brass.group.synth" => "brass-synthesizer",
        "synth.effects.rain" => "rain-synth",
        "synth.effects.soundtrack" => "soundtrack-synth",
        "synth.effects.crystal" => "crystal-synth",
        "synth.effects.atmosphere" => "atmosphere-synth",
        "synth.effects.brightness" => "brightness-synth",
        "synth.effects.goblins" => "goblins-synth",
        "synth.effects.echoes" => "echoes-synth",
        "synth.effects.sci-fi" => "sci-fi-synth",
        "synth.pad.polysynth" => "poly-synth",
        "synth.pad.choir" => "choir-synth",
        "synth.pad.bowed" => "bowed-synth",
        "synth.pad.metallic" => "metallic-synth",
        "synth.pad.halo" => "halo-synth",
        "synth.pad.sweep" => "pad-synth",
        _ => return None,
    })
}

use ariolos_gm as gm;

/// The sound a part has by its own `midiInstrument`: the one of its program, and with the
/// piano's program (also written for a name outside General MIDI) the one of its name.
fn own_sound(name: Option<&str>, program: Option<u8>) -> Option<&'static str> {
    match program {
        Some(p) if p != PIANO => gm::PROGRAMS.get(usize::from(p))?.1,
        _ => match name?.to_ascii_lowercase().as_str() {
            "acoustic grand" => gm::PROGRAMS[usize::from(PIANO)].1,
            "bass drum" => Some("drum.bass-drum"),
            "crash cymbals" => Some("metal.cymbal.crash"),
            _ => None,
        },
    }
}

#[test]
fn gm_sounds_keep_their_templates_after_renaming_or_annotation() {
    for (program, sound, id) in [
        (4, "keyboard.piano.electric", "electric-piano"),
        (17, "keyboard.organ.percussive", "percussive-organ"),
        (18, "keyboard.organ.rotary", "rotary-organ"),
        (23, "keyboard.bandoneon", "concertina"),
        (30, "pluck.guitar.electric", "electric-guitar"),
        (38, "pluck.bass.synth", "bass-synthesizer"),
        (44, "strings.group", "strings"),
        (52, "voice.aa", "voice"),
        (61, "brass.group", "brass"),
        (62, "brass.group.synth", "brass-synthesizer"),
        (78, "wind.flutes.whistle", "d-tin-whistle"),
        (88, "synth.pad", "new-age-synth"),
        (113, "metal.bells.agogo", "agogo-bells"),
    ] {
        for label in [sound, "custom.voice"] {
            let t = template(Some(label), Some("Solo"), Some(program), 0).unwrap();
            assert_eq!((t.id, &*t.instrument_id), (id, label));
        }
    }
}

#[test]
fn every_gm_program_has_the_template_of_its_sound_or_none() {
    // Programs (0-based) whose sound has no row.
    const NONE: [u8; 21] = [
        10, 15, 31, 54, 55, 76, 82, 83, 84, 85, 86, 87, 118, 119, 120, 121, 122, 124, 125, 126, 127,
    ];
    for (p, (name, sound)) in gm::PROGRAMS.iter().enumerate() {
        let p = p as u8;
        let named = template(*sound, Some(name), Some(p), 0);
        assert_eq!(named.is_none(), NONE.contains(&p), "{name}");
        // Without the sound the part has the same template, the piano apart.
        if p != PIANO {
            let plain = template(None, Some(name), Some(p), 0);
            assert_eq!(plain.map(|t| t.id), named.map(|t| t.id), "{name}");
        }
    }
    let grand = template(gm::PROGRAMS[0].1, Some("acoustic grand"), Some(PIANO), 0).unwrap();
    assert_eq!(
        (grand.id, &*grand.instrument_id),
        ("grand-piano", "keyboard.piano.grand")
    );
}

/// General MIDI programs (0-based) whose notes sustain under the player's control (organs,
/// bowed strings, ensembles and voices, brass, winds, synth leads and pads, bagpipe, fiddle,
/// shanai): `ariolos-midi` plays dynamics on their held notes (`expression.rs`),
/// all other sounds and the drums by velocity alone. MuseScore swells a held note under a
/// hairpin unless the instrument says `singleNoteDynamics` 0 (else a held piano note grows
/// louder in its MIDI and audio).
pub fn sustained(program: u8) -> bool {
    matches!(program, 16..=23 | 40..=44 | 48..=54 | 56..=95 | 109..=111)
}

/// One row of MuseScore's articulation table: the articulation (`None` for notes without
/// one), velocity and gate time in percent of the note's own.
pub type Articulation = (Option<&'static str>, u32, u32);

/// The articulation table of every instrument: the lengths `ariolos-midi` plays
/// (staccatissimo a quarter, staccato half, portato three quarters, marcato two thirds) and
/// its velocity offsets (accent +16, marcato +24) as MuseScore's percentages at mf (velocity
/// 80). MuseScore applies the unnamed row to notes not slurred into the next and each sign's
/// own row to a note that carries it; without a table it plays marcato at full length and
/// 144 % velocity.
pub const ARTICULATIONS: [Articulation; 7] = [
    (None, 100, 100),
    (Some("staccatissimo"), 100, 25),
    (Some("staccato"), 100, 50),
    (Some("portato"), 100, 75),
    (Some("tenuto"), 100, 100),
    (Some("marcato"), 130, 67),
    (Some("accent"), 120, 100),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percussion_sounds_on_pitched_staves_get_their_percussion_template() {
        assert_eq!(
            template(Some("drum.bass-drum"), Some("bass drum"), None, 0)
                .unwrap()
                .id,
            "bass-drum"
        );
        assert_eq!(
            template(Some("metal.cymbal.crash"), None, None, 0)
                .unwrap()
                .id,
            "cymbal"
        );
        let synth_drum = template(Some("drum.tom-tom.synth"), Some("synth drum"), Some(118), 0);
        assert!(synth_drum.is_none());
    }

    #[test]
    fn drum_parts_of_one_named_percussion_sound_get_its_template() {
        let crash = [Some(49)];
        let cymbal = drum_template(Some("metal.cymbal.crash"), &crash);
        assert_eq!(
            (cymbal.id, &*cymbal.instrument_id),
            ("cymbal", "metal.cymbal.crash")
        );
        assert_eq!(
            drum_template(Some("wood.wood-block"), &[Some(76)]).id,
            "wood-blocks"
        );
        assert_eq!(drum_template(None, &[Some(36), Some(42)]).id, "drumset");
        assert_eq!(drum_template(None, &[]).id, "drumset");
        // A pitched or unknown sound on a drum part keeps the kit.
        assert_eq!(drum_template(Some("drum.timpani"), &crash).id, "drumset");
        assert_eq!(drum_template(Some("keyboard.piano"), &crash).id, "drumset");
        assert_eq!(
            drum_template(Some("drum.tom-tom.synth"), &crash).id,
            "drumset"
        );
    }

    #[test]
    fn drum_parts_of_crash_cymbals_alone_are_the_crash_cymbal() {
        let c = drum_template(None, &[Some(49)]);
        assert_eq!(
            (c.id, &*c.instrument_id),
            ("crash-cymbal", "metal.cymbal.crash")
        );
        assert_eq!(
            drum_template(None, &[Some(49), Some(57)]).id,
            "crash-cymbal"
        );
        // With another drum, or a score instrument without a key, the kit.
        assert_eq!(drum_template(None, &[Some(49), Some(51)]).id, "drumset");
        assert_eq!(drum_template(None, &[Some(49), None]).id, "drumset");
    }

    #[test]
    fn drum_parts_of_bass_drums_alone_are_the_bass_drum() {
        let b = drum_template(None, &[Some(36)]);
        assert_eq!((b.id, &*b.instrument_id), ("bass-drum", "drum.bass-drum"));
        assert_eq!(drum_template(None, &[Some(35)]).id, "bass-drum");
        assert_eq!(drum_template(None, &[Some(35), Some(36)]).id, "bass-drum");
        // With another drum, a crash cymbal or a score instrument without a key, the kit.
        assert_eq!(drum_template(None, &[Some(36), Some(38)]).id, "drumset");
        assert_eq!(drum_template(None, &[Some(36), Some(49)]).id, "drumset");
        assert_eq!(drum_template(None, &[Some(36), None]).id, "drumset");
        // A named sound decides first.
        assert_eq!(
            drum_template(Some("metal.cymbal.crash"), &[Some(36)]).id,
            "cymbal"
        );
        assert_eq!(
            drum_template(Some("keyboard.piano"), &[Some(36)]).id,
            "drumset"
        );
    }

    #[test]
    fn sounds_without_a_gm_program_have_their_own_template_at_any_transposition() {
        for (sound, id) in [
            ("wind.reed.clarinet.bass", "bass-clarinet"),
            ("brass.trombone.bass", "bass-trombone"),
            ("wind.reed.contrabassoon", "contrabassoon"),
            ("wind.flutes.flute.alto", "alto-flute"),
            ("wind.flutes.flute.bass", "bass-flute"),
        ] {
            // Concert pitch, a bass clarinet's ninth, a contrabassoon's octave, an alto
            // flute's fourth, and a transposition no template row names.
            for chromatic in [0, -14, -12, -5, 7] {
                let t = template(Some(sound), Some("clarinet"), Some(71), chromatic).unwrap();
                assert_eq!(
                    (t.id, &*t.instrument_id),
                    (id, sound),
                    "{sound} {chromatic}"
                );
            }
        }
        // The clarinet's own sound still follows the transposition.
        assert!(template(Some("wind.reed.clarinet"), Some("clarinet"), Some(71), -12).is_none());
    }

    #[test]
    fn choir_voices_and_clarinets_by_key_have_their_own_template() {
        for (sound, id) in [
            ("voice.soprano", "soprano"),
            ("voice.alto", "alto"),
            ("voice.tenor", "tenor"),
            ("voice.bass", "bass"),
            ("wind.reed.clarinet.a", "a-clarinet"),
            ("wind.reed.clarinet.bflat", "bb-clarinet"),
            ("wind.reed.clarinet.eflat", "eb-clarinet"),
        ] {
            for (gm, program, chromatic) in [("choir aahs", 52, 0), ("clarinet", 71, -3)] {
                let t = template(Some(sound), Some(gm), Some(program), chromatic).unwrap();
                assert_eq!((t.id, &*t.instrument_id), (id, sound), "{sound} {gm}");
            }
        }
    }

    #[test]
    fn a_sound_without_a_row_leaves_the_template_of_the_part_without_it() {
        let ids = |sound, gm, program, chromatic| {
            let t = template(Some(sound), gm, program, chromatic)?;
            Some((t.id, t.instrument_id.into_owned()))
        };
        // The exporter's own sound for the name decides.
        assert_eq!(
            ids("voice.child", Some("choir aahs"), Some(52), 0),
            Some(("voice", "voice.child".into()))
        );
        assert_eq!(
            ids("brass.cornet", Some("Trumpet"), Some(56), -2),
            Some(("bb-trumpet", "brass.cornet".into()))
        );
        assert_eq!(
            ids(
                "wind.reed.clarinet.contrabass",
                Some("clarinet"),
                Some(71),
                -2
            ),
            Some(("bb-clarinet", "wind.reed.clarinet.contrabass".into()))
        );
        // A sound with a row of its own, and a name that is no GM name.
        assert_eq!(
            ids("keyboard.organ.rotary", Some("rock organ"), Some(18), 0),
            Some(("rotary-organ", "keyboard.organ.rotary".into()))
        );
        assert_eq!(
            ids("voice.child", Some("Child"), Some(0), 0),
            Some(("piano", "voice.child".into()))
        );
        assert_eq!(
            ids("voice.child", None, None, 0),
            Some(("piano", "voice.child".into()))
        );
        // A changed instrument is named by its `instrumentName`: a music box called "Flute".
        assert_eq!(
            ids("pitched-percussion.music-box", Some("Flute"), Some(10), 0),
            None
        );
        // A pitched staff of a percussion sound keeps its percussion template.
        assert_eq!(
            ids("voice.child", Some("Bass Drum"), Some(0), 0),
            Some(("bass-drum", "voice.child".into()))
        );
        // Where the part without the sound has no template, it has none with it.
        assert_eq!(ids("voice.child", Some("music box"), Some(10), 0), None);
        assert_eq!(ids("voice.child", Some("synth drum"), Some(118), 0), None);
        assert_eq!(ids("voice.child", Some("clarinet"), Some(71), -12), None);
        assert_eq!(
            ids("voice.child", Some("guitar harmonics"), Some(31), 0),
            None
        );
    }

    #[test]
    fn voice_oohs_keep_their_sound_id() {
        let oo = template(Some("voice.oo"), Some("voice oohs"), None, 0).unwrap();
        assert_eq!((oo.id, &*oo.instrument_id), ("voice", "voice.oo"));
        for sound in ["voice.aa", "voice.vocals"] {
            let aahs = template(Some(sound), Some("choir aahs"), None, 0).unwrap();
            assert_eq!((aahs.id, &*aahs.instrument_id), ("voice", sound));
        }
    }

    #[test]
    fn variant_templates_keep_the_source_sound_id() {
        let ids = |sound, chromatic| {
            let t = template(Some(sound), None, None, chromatic).unwrap();
            (t.id, t.instrument_id.into_owned())
        };
        // A trumpet at concert pitch keeps its sound: not `brass.trumpet.c`.
        assert_eq!(
            ids("brass.trumpet", 0),
            ("c-trumpet", "brass.trumpet".into())
        );
        assert_eq!(
            ids("brass.trumpet", -2),
            ("bb-trumpet", "brass.trumpet".into())
        );
        assert_eq!(
            ids("wind.reed.clarinet", -2),
            ("bb-clarinet", "wind.reed.clarinet".into())
        );
        assert_eq!(
            ids("wind.reed.clarinet", -14),
            ("bass-clarinet", "wind.reed.clarinet".into())
        );
        assert_eq!(
            ids("keyboard.piano.electric", 0),
            ("electric-piano", "keyboard.piano.electric".into())
        );
        assert_eq!(
            ids("drum.bass-drum", 0),
            ("bass-drum", "drum.bass-drum".into())
        );
        // Without a sound, the template's own.
        let gm = template(None, Some("overdriven guitar"), Some(29), 0).unwrap();
        assert_eq!(&*gm.instrument_id, "pluck.guitar.electric");
        assert_eq!(
            &*template(None, None, None, 0).unwrap().instrument_id,
            "keyboard.piano"
        );
    }

    #[test]
    fn playback_follows_the_rust_midi() {
        assert!(sustained(73) && sustained(40) && sustained(52) && sustained(19));
        assert!(!sustained(0) && !sustained(46) && !sustained(47) && !sustained(24));
        assert_eq!(ARTICULATIONS[0], (None, 100, 100));
        assert!(ARTICULATIONS.contains(&(Some("marcato"), 130, 67)));
    }

    #[test]
    fn transposing_winds_follow_their_transposition() {
        assert_eq!(
            template(Some("wind.reed.clarinet"), None, None, -2)
                .unwrap()
                .id,
            "bb-clarinet"
        );
        assert_eq!(
            template(Some("wind.reed.clarinet"), None, None, 0)
                .unwrap()
                .id,
            "c-clarinet"
        );
        assert!(template(Some("wind.reed.clarinet"), Some("clarinet"), Some(71), -5).is_none());
        assert_eq!(
            template(Some("brass.trumpet"), None, None, -2).unwrap().id,
            "bb-trumpet"
        );
        assert_eq!(
            template(Some("brass.french-horn"), None, None, -7)
                .unwrap()
                .id,
            "horn"
        );
    }

    #[test]
    fn names_that_are_no_gm_instrument_play_the_piano() {
        // `midiInstrument = "Violin"`: no sound, the piano's program, as `ariolos-midi` plays.
        for name in ["Violin", "piano", "strings", "acoustic grand piano"] {
            let t = template(None, Some(name), Some(0), 0).unwrap();
            assert_eq!(
                (t.id, &*t.instrument_id),
                ("piano", "keyboard.piano"),
                "{name}"
            );
        }
        assert_eq!(template(None, Some(""), None, 0).unwrap().id, "piano");
        // A program whose sound has no row has no template: no guess.
        assert!(template(None, Some("music box"), Some(10), 0).is_none());
        assert!(template(None, Some("guitar harmonics"), Some(31), 0).is_none());
    }

    #[test]
    fn falls_back_to_the_program_then_the_piano() {
        for (name, program, id) in [
            ("overdriven guitar", 29, "electric-guitar"),
            ("Part", 108, "kalimba"),
            ("tremolo strings", 44, "strings"),
        ] {
            assert_eq!(template(None, Some(name), Some(program), 0).unwrap().id, id);
        }
        assert_eq!(template(None, None, None, 0).unwrap().id, "piano");
        assert!(template(Some("pluck.dulcimer"), Some("dulcimer"), Some(15), 0).is_none());
    }
}
