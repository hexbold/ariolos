//! The instrument catalogue of the import: the General MIDI Level 1 programs under the names
//! the LilyPond input language accepts for `midiInstrument` (one name per program, in program
//! order), display labels, the words of track names, and MusicXML sound ids.
//!
//! General MIDI System Level 1 defines the programs and the percussion keys
//! (<https://midi.org/general-midi-level-1>); the MusicXML 4.0 standard sounds define the
//! sound ids (<https://www.w3.org/2021/06/musicxml40/listings/sounds.xml/>).

pub use ariolos_engrave::ir::GM_DRUMS;
pub use ariolos_gm::PROGRAMS;
/// Percussion is not a program: the instrument of a part on the percussion channel.
pub const DRUMS: &str = "drums";

/// Display labels where the GM name is not what a score prints.
const LABELS: &[(&str, &str)] = &[
    ("acoustic grand", "Piano"),
    ("bright acoustic", "Bright Piano"),
    ("electric grand", "Electric Grand Piano"),
    ("honky-tonk", "Honky-tonk Piano"),
    ("clav", "Clavinet"),
    ("orchestral harp", "Harp"),
    ("french horn", "Horn"),
    ("string ensemble 1", "Strings"),
    ("string ensemble 2", "Strings"),
    ("choir aahs", "Choir"),
    ("voice oohs", "Voice"),
    ("contrabass", "Contrabass"),
    ("acoustic guitar (nylon)", "Guitar"),
    ("acoustic guitar (steel)", "Steel-string Guitar"),
    ("acoustic bass", "Bass"),
    ("timpani", "Timpani"),
    ("drums", "Drums"),
];

/// Track-name words that name an instrument without being its GM name.
const WORDS: &[(&str, &str)] = &[
    ("piano", "acoustic grand"),
    ("klavier", "acoustic grand"),
    ("pianoforte", "acoustic grand"),
    ("keys", "acoustic grand"),
    ("horn", "french horn"),
    ("horns", "french horn"),
    ("harp", "orchestral harp"),
    ("guitar", "acoustic guitar (nylon)"),
    ("organ", "church organ"),
    ("strings", "string ensemble 1"),
    ("violins", "violin"),
    ("violas", "viola"),
    ("cellos", "cello"),
    ("violoncello", "cello"),
    ("bass", "contrabass"),
    ("basses", "contrabass"),
    ("doublebass", "contrabass"),
    ("choir", "choir aahs"),
    ("chorus", "choir aahs"),
    ("voice", "voice oohs"),
    ("vocals", "voice oohs"),
    ("vocal", "voice oohs"),
    ("soprano", "choir aahs"),
    ("alto", "choir aahs"),
    ("tenor", "choir aahs"),
    ("baritone", "choir aahs"),
    ("sax", "alto sax"),
    ("saxophone", "alto sax"),
    ("drums", "drums"),
    ("drum", "drums"),
    ("percussion", "drums"),
    ("kit", "drums"),
    ("timp", "timpani"),
    ("trumpets", "trumpet"),
    ("trombones", "trombone"),
    ("flutes", "flute"),
    ("oboes", "oboe"),
    ("clarinets", "clarinet"),
    ("bassoons", "bassoon"),
    ("celeste", "celesta"),
    ("glock", "glockenspiel"),
];

/// Track-name phrases that name an instrument, in order (the first phrase found wins).
const PHRASES: &[(&str, &str)] = &[
    ("electric bass", "electric bass (finger)"),
    ("bass guitar", "electric bass (finger)"),
    ("electric guitar", "electric guitar (clean)"),
    ("acoustic guitar", "acoustic guitar (nylon)"),
    ("double bass", "contrabass"),
    ("string bass", "contrabass"),
    ("grand piano", "acoustic grand"),
    ("electric piano", "electric piano 1"),
    ("bass drum", "drums"),
    ("snare drum", "drums"),
    ("drum kit", "drums"),
    ("drum set", "drums"),
];

/// Every drum name of a key in table order (empty when unmapped).
pub fn drum_names(key: i64) -> Vec<&'static str> {
    GM_DRUMS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, pairs)| pairs.iter().flat_map(|(n, a)| [*n, *a]).collect())
        .unwrap_or_default()
}

/// The zero-based program of a catalogue name.
pub fn program_of(name: &str) -> Option<u8> {
    PROGRAMS
        .iter()
        .position(|(n, _)| *n == name)
        .map(|i| i as u8)
}

/// The 128 names in program order.
pub fn names() -> Vec<&'static str> {
    PROGRAMS.iter().map(|(n, _)| *n).collect()
}

/// The catalogue name of a zero-based program (`acoustic grand` when unknown).
pub fn program_name(program0: Option<u8>) -> &'static str {
    program0
        .and_then(|p| PROGRAMS.get(usize::from(p)))
        .map_or("acoustic grand", |(n, _)| *n)
}

/// The display label of a name: [`LABELS`], else the name with its first character upper-cased.
pub fn label(name: &str) -> String {
    if let Some((_, l)) = LABELS.iter().find(|(n, _)| *n == name) {
        return (*l).to_string();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The lower-cased track name with every run outside `a-z0-9()+ -` a space, padded by a space.
fn track_words(track: &str) -> String {
    let mut t = String::from(" ");
    let mut in_run = false;
    for c in crate::text::lowercase(track).chars() {
        if matches!(c, 'a'..='z' | '0'..='9' | '(' | ')' | '+' | ' ' | '-') {
            t.push(c);
            in_run = false;
        } else if !in_run {
            t.push(' ');
            in_run = true;
        }
    }
    t.push(' ');
    t
}

/// The instrument a track name states: the longest catalogue name on word boundaries, else
/// the first phrase, else a single unambiguous word.
pub fn from_track_name(track: &str) -> Option<&'static str> {
    let t = track_words(track);
    let mut best: Option<&'static str> = None;
    for (name, _) in PROGRAMS {
        if t.contains(&format!(" {name} ")) && best.is_none_or(|b| name.len() > b.len()) {
            best = Some(name);
        }
    }
    if best.is_some() {
        return best;
    }
    for (phrase, name) in PHRASES {
        if t.contains(&format!(" {phrase} ")) {
            return Some(name);
        }
    }
    let mut hits: Vec<&'static str> = Vec::new();
    for w in t.split(' ').filter(|w| !w.is_empty()) {
        if let Some((_, name)) = WORDS.iter().find(|(word, _)| *word == w) {
            if !hits.contains(name) {
                hits.push(name);
            }
        }
    }
    // "Bass Drum" names two instruments: no guess.
    (hits.len() == 1).then(|| hits[0])
}

/// MusicXML 4.0 standard sound ids of an instrument family: each gives the instrument the
/// family's word or phrase gives in a track name ([`WORDS`], [`PHRASES`]), whichever programs
/// carry the id.
const FAMILY_SOUNDS: &[(&str, &str)] = &[
    ("keyboard.piano", "piano"),
    ("keyboard.piano.electric", "electric piano"),
    ("keyboard.organ", "organ"),
    ("pluck.guitar", "guitar"),
    ("pluck.guitar.electric", "electric guitar"),
    ("strings.group", "strings"),
];

/// Sound ids that MusicXML files may carry for these programs without a program number. The
/// first five are MusicXML 4.0 standard sounds that no program carries, the last two are
/// outside the standard.
const EXPORTED_SOUNDS: &[(&str, &str)] = &[
    ("keyboard.concertina", "concertina"),
    ("pluck.dulcimer", "dulcimer"),
    ("effect.bass-string-slap", "slap bass 1"),
    ("voice.vocals", "choir aahs"),
    ("effect.whistle", "whistle"),
    ("keyboard.electric", "electric grand"),
    ("synth.brass.group", "synthbrass 1"),
];

/// The instrument of a MusicXML `<instrument-sound>`, read when a part states no program:
/// [`FAMILY_SOUNDS`], then [`EXPORTED_SOUNDS`], else the first program that carries the id.
pub fn from_sound(sound: &str) -> Option<&'static str> {
    if let Some((_, words)) = FAMILY_SOUNDS.iter().find(|(id, _)| *id == sound) {
        return from_track_name(words);
    }
    if let Some((_, name)) = EXPORTED_SOUNDS.iter().find(|(id, _)| *id == sound) {
        return Some(name);
    }
    PROGRAMS
        .iter()
        .find(|(_, id)| *id == Some(sound))
        .map(|(name, _)| *name)
}

#[test]
fn musicxml_sound_fallback_uses_program_order_and_reads_non_standard_ids() {
    assert_eq!(from_sound("brass.trumpet"), Some("trumpet"));
    assert_eq!(
        from_sound("keyboard.piano.electric"),
        Some("electric piano 1")
    );
    assert_eq!(from_sound("keyboard.electric"), Some("electric grand"));
    assert_eq!(
        from_sound("keyboard.organ.percussive"),
        Some("percussive organ")
    );
    assert_eq!(from_sound("brass.group.synth"), Some("synthbrass 1"));
    assert_eq!(from_sound("synth.brass.group"), Some("synthbrass 1"));
    for (id, words) in FAMILY_SOUNDS {
        assert!(from_track_name(words).is_some(), "{id}: {words}");
    }
    for (id, name) in EXPORTED_SOUNDS {
        assert!(program_of(name).is_some(), "{id}: {name}");
        assert!(PROGRAMS.iter().all(|(_, s)| *s != Some(*id)), "{id}");
    }
    for (index, &(name, sound)) in PROGRAMS.iter().enumerate() {
        assert_eq!(program_of(name), Some(index as u8), "{name}");
        let Some(id) = sound else { continue };
        // the id of a program gives a program: the family's instrument, else the first
        // program that carries the id
        let read = from_sound(id).unwrap_or_else(|| panic!("{id}"));
        if !FAMILY_SOUNDS.iter().any(|(family, _)| *family == id) {
            let first = PROGRAMS.iter().find(|(_, s)| *s == Some(id)).unwrap().0;
            assert_eq!(read, first, "{id}");
        }
    }
}

/// The suggested instrument: drums for percussion, else the track name's instrument when
/// `prefer_name` or without a program, else the program's (`acoustic grand` without either).
pub fn suggest(
    program0: Option<u8>,
    track_name: &str,
    percussion: bool,
    prefer_name: bool,
) -> &'static str {
    if percussion {
        return DRUMS;
    }
    let named = from_track_name(track_name).filter(|n| *n != DRUMS);
    if let Some(named) = named {
        if prefer_name || program0.is_none() {
            return named;
        }
    }
    match program0 {
        None => "acoustic grand",
        Some(p) => program_name(Some(p)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_drum_names() {
        assert_eq!(PROGRAMS.len(), 128);
        assert_eq!(names()[0], "acoustic grand");
        assert_eq!(names()[127], "gunshot");
        assert_eq!(program_of("violin"), Some(40));
        assert_eq!(program_of("drums"), None);
        assert_eq!(program_name(Some(42)), "cello");
        assert_eq!(program_name(Some(200)), "acoustic grand");
        assert_eq!(program_name(None), "acoustic grand");
        assert_eq!(
            drum_names(37),
            vec![
                "sidestick",
                "ss",
                "hisidestick",
                "ssh",
                "losidestick",
                "ssl"
            ]
        );
        assert!(drum_names(34).is_empty());
    }

    #[test]
    fn labels() {
        assert_eq!(label("acoustic grand"), "Piano");
        assert_eq!(label("drums"), "Drums");
        assert_eq!(label("violin"), "Violin");
        assert_eq!(label("ßx"), "SSx");
        assert_eq!(label(""), "");
    }

    #[test]
    fn track_names() {
        assert_eq!(from_track_name("English Horn"), Some("english horn"));
        assert_eq!(from_track_name("Horn in F"), Some("french horn"));
        assert_eq!(from_track_name("Violin I"), Some("violin"));
        assert_eq!(
            from_track_name("Electric Bass"),
            Some("electric bass (finger)")
        );
        assert_eq!(from_track_name("Bass Drum"), Some("drums"));
        assert_eq!(from_track_name("Bass, Drum"), None);
        assert_eq!(
            from_track_name("Acoustic Guitar (nylon)"),
            Some("acoustic guitar (nylon)")
        );
        assert_eq!(from_track_name("Klavier"), Some("acoustic grand"));
        assert_eq!(from_track_name("Piano/Keys"), Some("acoustic grand"));
        assert_eq!(from_track_name(""), None);
        assert_eq!(from_track_name("Trumpet\tin Bb"), Some("trumpet"));
    }

    #[test]
    fn sounds_and_suggestions() {
        assert_eq!(from_sound("keyboard.piano"), Some("acoustic grand"));
        assert_eq!(from_sound("keyboard.electric"), Some("electric grand"));
        assert_eq!(from_sound("strings.group"), Some("string ensemble 1"));
        assert_eq!(from_sound("keyboard.concertina"), Some("concertina"));
        assert_eq!(from_sound("voice.vocals"), Some("choir aahs"));
        assert_eq!(from_sound("pluck.guitar"), Some("acoustic guitar (nylon)"));
        assert_eq!(from_sound("keyboard.organ"), Some("church organ"));
        assert_eq!(
            from_sound("pluck.guitar.electric"),
            Some("electric guitar (clean)")
        );
        // ids a program carries
        assert_eq!(from_sound("keyboard.piano.grand"), Some("acoustic grand"));
        assert_eq!(from_sound("keyboard.clavichord"), Some("clav"));
        assert_eq!(from_sound("keyboard.organ.rotary"), Some("rock organ"));
        assert_eq!(from_sound("voice.aa"), Some("choir aahs"));
        // ids of existing files that no program carries
        assert_eq!(from_sound("pluck.dulcimer"), Some("dulcimer"));
        assert_eq!(from_sound("effect.bass-string-slap"), Some("slap bass 1"));
        assert_eq!(from_sound("effect.whistle"), Some("whistle"));
        assert_eq!(from_sound(""), None);
        assert_eq!(from_sound("nothing.here"), None);
        assert_eq!(suggest(Some(0), "Violin", false, false), "acoustic grand");
        assert_eq!(suggest(Some(0), "Violin", false, true), "violin");
        assert_eq!(suggest(None, "Violin", false, false), "violin");
        assert_eq!(suggest(None, "Drums", false, true), "acoustic grand");
        assert_eq!(suggest(Some(40), "Drums", true, true), DRUMS);
        assert_eq!(suggest(Some(56), "", false, true), "trumpet");
    }
}
