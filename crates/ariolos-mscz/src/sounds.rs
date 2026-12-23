//! The Muse Sounds of a written score. [`audiosettings`] is the `audiosettings.json` that
//! MuseScore 4 reads from an `.mscz`: one track per part and instrument, bound to a sound of the
//! free Muse Sounds packs, or to MuseScore's own MS Basic where no pack has the instrument. The
//! sound profile is MuseScore Basic, so an instrument added later does not select a paid pack.
//! The table maps MuseScore's instrument ids (`instruments.rs`) to the catalogue numbers of Muse
//! Sounds. An instrument without an entry is never given a similar one.

use crate::error::{Code, Refusal, R};
use crate::model::{ElKind, InstrOut, Out};

/// One Muse Sounds resource: catalogue number (which selects it), name and pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub uid: u32,
    pub name: &'static str,
    pub pack: &'static str,
}

type Row = (u32, &'static str, &'static str);

/// Per pack: (number, catalogue name, space-separated MuseScore instrument ids). Transposing
/// variants share a sound.
#[rustfmt::skip]
const GROUPS: &[(&str, &[Row])] = &[
    ("Muse Strings", &[
        (103, "Violin 1 Solo", "violin"), (105, "Viola Solo", "viola"),
        (106, "Cello Solo", "violoncello"), (95, "Contrabasses", "contrabass"),
        (91, "Violins 1", "violins"), (93, "Violas", "violas"),
        (94, "Cellos", "violoncellos"), (95, "Contrabasses", "contrabasses"),
    ]),
    ("Muse Woodwinds", &[
        (118, "Flute 1", "flute"), (120, "Piccolo", "piccolo"),
        (121, "Alto Flute", "alto-flute"), (122, "Bass Flute", "bass-flute"),
        (123, "Contrabass Flute", "contrabass-flute"), (124, "Oboe", "oboe"),
        (125, "English Horn", "english-horn"), (126, "Clarinet in Eb", "eb-clarinet"),
        (127, "Clarinet in Bb", "bb-clarinet a-clarinet c-clarinet clarinet"),
        (128, "Bass Clarinet", "bass-clarinet"),
        (129, "Soprano Saxophone", "soprano-saxophone"),
        (130, "Alto Saxophone", "alto-saxophone"), (131, "Tenor Saxophone", "tenor-saxophone"),
        (132, "Baritone Saxophone", "baritone-saxophone"), (133, "Bassoon", "bassoon"),
        (134, "Contrabassoon", "contrabassoon"),
    ]),
    ("Muse Brass", &[
        (108, "French Horn", "f-horn horn bb-horn-alto bb-horn-basso a-horn ab-horn c-horn \
            c-horn-alto c-horn-bass d-horn e-horn eb-horn g-horn vienna-horn"),
        (110, "Trumpet", "bb-trumpet c-trumpet d-trumpet eb-trumpet f-trumpet trumpet"),
        (112, "Trombone", "trombone tenor-trombone"), (113, "Bass Trombone", "bass-trombone"),
        (114, "Cimbasso", "cimbasso"), (115, "Tuba", "tuba bb-tuba c-tuba eb-tuba f-tuba"),
    ]),
    ("Muse Keys", &[
        (167, "Piano", "piano grand-piano"), (170, "Upright Piano", "upright-piano"),
        (168, "Harpsichord", "harpsichord"), (166, "Celesta", "celesta"),
    ]),
    ("Muse Percussion", &[
        (135, "Bass Drum", "bass-drum"), (136, "Bell Tree", "bell-tree"),
        (137, "Bongos", "bongos"), (138, "Cabasa", "cabasa"),
        (139, "Castanets", "castanets"), (140, "Claves", "claves"),
        (141, "Cowbell", "cowbell"), (142, "Crotales", "crotales"),
        (144, "Glockenspiel", "glockenspiel"), (145, "Gong", "gong"),
        (146, "Marimba", "marimba"), (147, "Mark Tree", "mark-tree"),
        (148, "Piatti", "cymbal crash-cymbals cymbals"), (149, "Shaker", "shaker"),
        (150, "Snare Drum", "snare-drum"), (151, "Suspended Cymbal", "crash-cymbal suspended-cymbal"),
        (153, "Tam-Tam", "tam-tam"), (154, "Tambourine", "tambourine"),
        (155, "Timbales", "timbales"), (156, "Timpani", "timpani"),
        (158, "Triangle", "triangle"), (159, "Tubular Bells", "tubular-bells"),
        (160, "Vibraphone", "vibraphone"), (161, "Wood Blocks", "wood-blocks wood-block"),
        (162, "Xylophone", "xylophone"), (177, "Sleigh Bells", "sleigh-bells"),
        (179, "Guiro", "guiro"), (180, "Maracas", "maracas"),
        (181, "Congas", "congas"), (182, "Cuica", "cuica"),
        (183, "SlapStick", "slapstick"), (184, "VibraSlap", "vibraslap"),
        (192, "Agogos", "agogos agogo-bells"),
        (143, "Field Drum", "military-drum"), (188, "GM Kit", "drumset"),
    ]),
    ("Muse Choir", &[
        (19, "Sopranos", "soprano"), (20, "Altos", "alto"),
        (21, "Tenors", "tenor"), (22, "Basses", "bass"),
        (23, "Full Choir", "choir"),
    ]),
    ("Muse Handbells", &[
        (205, "Handbells", "handbells hand-bells"), (206, "Handchimes", "handchimes hand-chimes"),
    ]),
];

/// The sound of an instrument id; no id stands in two rows.
fn listed(id: &str) -> Option<Sound> {
    GROUPS.iter().find_map(|&(pack, rows)| {
        rows.iter().find_map(|&(uid, name, ids)| {
            ids.split_ascii_whitespace()
                .any(|a| a == id)
                .then_some(Sound { uid, name, pack })
        })
    })
}

const SECTION_LABEL: &[&str] = &[
    "violins",
    "violinen",
    "violons",
    "violini",
    "violas",
    "violen",
    "bratschen",
    "cellos",
    "violoncellos",
    "violoncelli",
    "violoncelles",
    "contrabasses",
    "kontrabässe",
    "section",
    "ensemble",
];
const SOLO_LABEL: &[&str] = &["solo", "solist", "solistin", "soloist"];
const SECOND_LABEL: &[&str] = &["ii", "2", "second"];

/// Whether `label` holds one of `words` as a whole word.
fn has_word(label: &str, words: &[&str]) -> bool {
    label
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|run| words.contains(&run))
}

/// The sound of an instrument id under its lowered label. The label chooses solo or section, and
/// the second violins, only inside a string family the id names; other ids are never guessed
/// into one. An explicit solo wins over a section word.
fn sound(id: &str, label: &str) -> Option<Sound> {
    let (solo_id, section_id) = match id {
        "violin" | "violins" => ("violin", "violins"),
        "viola" | "violas" => ("viola", "violas"),
        "violoncello" | "violoncellos" => ("violoncello", "violoncellos"),
        _ => return listed(id),
    };
    let section =
        !has_word(label, SOLO_LABEL) && (id == section_id || has_word(label, SECTION_LABEL));
    if solo_id == "violin" && has_word(label, SECOND_LABEL) {
        let (uid, name) = if section {
            (92, "Violins 2")
        } else {
            (104, "Violin 2 Solo")
        };
        return Some(Sound {
            uid,
            name,
            pack: "Muse Strings",
        });
    }
    listed(if section { section_id } else { solo_id })
}

/// Text as a reader of the written `.mscx` gets it back: without the control characters the
/// writer drops (`xmlw::escape`), line ends as XML normalizes them.
fn as_read(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\t' | '\n' => out.push(c),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// One part and instrument of the score, with what the sound choice reads.
struct Track<'a> {
    /// `Part@id`, as `write::mscx` numbers the parts.
    part_id: String,
    /// The part's track name.
    part: &'a str,
    /// `Instrument@id`.
    id: &'static str,
    /// Lowered: the instrument's long name and, for the part's first instrument, the part's
    /// track name. A later instrument has its own role and number: the part's label must not
    /// turn changed violas into a solo or a first violin into a second.
    label: String,
}

fn label(instrument: &InstrOut, part: Option<&str>) -> String {
    let long = (!instrument.long_name.is_empty()).then_some(instrument.long_name.as_str());
    let parts: Vec<String> = long.into_iter().chain(part).map(as_read).collect();
    parts.join(" ").to_lowercase()
}

/// Each part's first instrument, then its instrument changes in the order they are written
/// (staff, measure, voice), once per instrument id of a part.
fn tracks(out: &Out) -> Vec<Track<'_>> {
    let mut tracks = Vec::new();
    let mut staff = 0;
    for (i, part) in out.parts.iter().enumerate() {
        let part_id = (i + 1).to_string();
        let mut seen = vec![part.instrument.template.id];
        tracks.push(Track {
            part_id: part_id.clone(),
            part: &part.track_name,
            id: part.instrument.template.id,
            label: label(&part.instrument, Some(&part.track_name)),
        });
        let staves = out.staves.iter().skip(staff).take(part.staves.len());
        staff += part.staves.len();
        for el in staves
            .flatten()
            .flat_map(|measure| measure.voices.iter().flatten())
        {
            let ElKind::InstrumentChange(instrument, _) = &el.kind else {
                continue;
            };
            let id = instrument.template.id;
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            tracks.push(Track {
                part_id: part_id.clone(),
                part: &part.track_name,
                id,
                label: label(instrument, None),
            });
        }
    }
    tracks
}

/// The sound of one part's instrument, `None` for MS Basic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assignment {
    /// `Part@id` in the file.
    pub part_id: String,
    /// `Instrument@id`, the MuseScore template id.
    pub instrument_id: &'static str,
    /// The part's track name, trimmed.
    pub part: String,
    pub sound: Option<Sound>,
}

/// The sound of every part and instrument, in score order.
pub fn assignments(out: &Out) -> Vec<Assignment> {
    tracks(out)
        .into_iter()
        .map(|t| Assignment {
            sound: sound(t.id, &t.label),
            part_id: t.part_id,
            instrument_id: t.id,
            part: as_read(t.part).trim().to_owned(),
        })
        .collect()
}

/// A JSON string. Every string written here is ASCII from this module's tables or a number.
fn quoted(s: &str) -> String {
    debug_assert!(s
        .bytes()
        .all(|b| (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\'));
    format!("\"{s}\"")
}

/// `audiosettings.json` in the track schema of MuseScore 4.7. `last.last.last` lets MuseScore
/// choose the MS Basic preset itself; the mixer state is the default.
pub fn audiosettings(out: &Out) -> R<String> {
    let tracks = tracks(out);
    if tracks.is_empty() {
        return Err(Refusal::new(Code::Structure));
    }
    let mut json = String::from("{\n  \"tracks\": [\n");
    for (i, t) in tracks.iter().enumerate() {
        let (id, kind, vendor, attributes) = match sound(t.id, &t.label) {
            Some(s) => {
                let uid = quoted(&s.uid.to_string());
                let attributes = [
                    ("museUID", uid.clone()),
                    ("museName", quoted(s.name)),
                    ("musePack", quoted(s.pack)),
                    ("museCategory", quoted(s.pack)),
                    ("museVendorName", quoted("Muse")),
                ]
                .to_vec();
                (uid, "muse_sampler_sound_pack", "MuseSounds", attributes)
            }
            None => {
                let attributes = [
                    ("playbackSetupData", quoted("last.last.last")),
                    ("soundFontName", quoted("MS Basic")),
                ]
                .to_vec();
                (quoted("MS Basic"), "fluid_soundfont", "Fluid", attributes)
            }
        };
        let attributes: Vec<String> = attributes
            .iter()
            .map(|(k, v)| format!("            \"{k}\": {v}"))
            .collect();
        json.push_str(&format!(
            "    {{\n      \"partId\": {part},\n      \"instrumentId\": {instrument},\n      \
             \"in\": {{\n        \"resourceMeta\": {{\n          \"id\": {id},\n          \
             \"type\": {kind},\n          \"vendor\": {vendor},\n          \
             \"hasNativeEditorSupport\": false,\n          \"attributes\": {{\n{attributes}\n          \
             }}\n        }},\n        \"unitConfiguration\": {{}}\n      }},\n      \
             \"out\": {{\n        \"auxSends\": [],\n        \"balance\": 0,\n        \
             \"forceMute\": false,\n        \"fxChain\": {{}},\n        \"muted\": false,\n        \
             \"solo\": false,\n        \"volumeDb\": 0\n      }}\n    }}{comma}\n",
            part = quoted(&t.part_id),
            instrument = quoted(t.id),
            kind = quoted(kind),
            vendor = quoted(vendor),
            attributes = attributes.join(",\n"),
            comma = if i + 1 < tracks.len() { "," } else { "" },
        ));
    }
    json.push_str("  ],\n  \"activeSoundProfile\": \"MuseScore Basic\"\n}");
    Ok(json)
}
