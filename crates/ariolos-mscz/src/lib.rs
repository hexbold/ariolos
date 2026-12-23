//! MuseScore 4 `.mscz` from the Ariolos MusicXML export, written without MuseScore.
//!
//! [`convert`] reads the MusicXML `ariolos-musicxml` writes (a known vocabulary, MusicXML 4.0
//! partwise), builds MuseScore's score model (parts and instruments, staves of measures with
//! up to four voices, chords with MIDI pitch and tpc spelling, tuplets, beams, graces,
//! spanners located relative to their start, texts, repeats, voltas, markers and jumps) and
//! writes `score.mscx`, a small `score_style.mss` and `META-INF/container.xml` into a ZIP of
//! stored members. Anything it cannot express refuses the whole score with a [`Refusal`]
//! whose code names the construct ([`CODES`]); it never writes a partial file. The format
//! follows the files MuseScore 4.7 writes. [`convert_with_muse_sounds`] adds the Muse Sounds of
//! every part, which [`muse_sounds`] lists.
#![forbid(unsafe_code)]

mod build;
mod error;
mod frac;
mod instruments;
mod model;
mod mx;
mod sounds;
mod write;
mod xmlw;
pub mod zip;

pub use error::{Code, Refusal, CODES};
pub use sounds::{Assignment, Sound};

/// The `museScore` format version written: 4.60 loads unchanged in MuseScore 4.7 (resaves
/// identical except element ids) and, unlike 4.70, in MuseScore 4.6.
pub const FORMAT_VERSION: &str = "4.60";

/// Largest MusicXML document accepted.
pub const MAX_DOCUMENT_BYTES: usize = mx::MAX_DOCUMENT_BYTES;

/// The members of a converted score, before zipping.
pub struct Package {
    pub mscx: String,
    pub style: String,
    pub container: String,
}

fn model(musicxml: &str) -> Result<model::Out, Refusal> {
    build::build(&mx::parse(musicxml)?)
}

fn package(out: &model::Out) -> Result<Package, Refusal> {
    Ok(Package {
        mscx: write::mscx(out)?,
        style: write::style(out),
        container: write::container(),
    })
}

fn utf8(musicxml: &[u8]) -> Result<&str, Refusal> {
    std::str::from_utf8(musicxml).map_err(|_| Refusal::new(Code::Unreadable))
}

/// The score, style and container of one MusicXML document.
pub fn convert_package(musicxml: &str) -> Result<Package, Refusal> {
    package(&model(musicxml)?)
}

/// The `.mscz` bytes of one MusicXML document (UTF-8).
pub fn convert(musicxml: &[u8]) -> Result<Vec<u8>, Refusal> {
    let p = convert_package(utf8(musicxml)?)?;
    zip::write(&[
        ("score.mscx", p.mscx.as_bytes()),
        ("score_style.mss", p.style.as_bytes()),
        ("META-INF/container.xml", p.container.as_bytes()),
    ])
    .ok_or_else(|| Refusal::new(Code::Limit))
}

/// [`convert`]'s file with the Muse Sounds of every part in `audiosettings.json`.
pub fn convert_with_muse_sounds(musicxml: &[u8]) -> Result<Vec<u8>, Refusal> {
    let out = model(utf8(musicxml)?)?;
    let p = package(&out)?;
    let audio = sounds::audiosettings(&out)?;
    zip::write(&[
        ("score.mscx", p.mscx.as_bytes()),
        ("score_style.mss", p.style.as_bytes()),
        ("META-INF/container.xml", p.container.as_bytes()),
        ("audiosettings.json", audio.as_bytes()),
    ])
    .ok_or_else(|| Refusal::new(Code::Limit))
}

/// The sound [`convert_with_muse_sounds`] gives each part and instrument. A score [`convert`]
/// refuses is refused here too.
pub fn muse_sounds(musicxml: &[u8]) -> Result<Vec<Assignment>, Refusal> {
    let out = model(utf8(musicxml)?)?;
    package(&out)?;
    Ok(sounds::assignments(&out))
}
