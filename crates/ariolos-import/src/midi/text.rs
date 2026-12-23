//! S14 part 1, texts: decoding, the names of tracks and channels, title and
//! copyright, lyric conventions, markers and their MuseScore duplicates, and which note track
//! a lyric-only track belongs to. Not the crate-level `text` module (string helpers). Placing
//! the syllables on notes and verses is S15's (`emit.rs`).
//!
//! Input: the conductor's [`TextEvent`]s. Output: decoded names ([`Texts`]), the header
//! ([`Header`]), syllables with their word structure ([`Lyrics`]), markers.
//!
//! Rules:
//!
//! - **Decoding.** UTF-8 when the bytes are valid UTF-8 (a byte-order mark is dropped), else
//!   CP1252. When the bytes are not UTF-8 and hold a run of two or more bytes above 0x7F
//!   (Shift-JIS, CP1251, EUC-KR look like that; Latin text rarely does), the text is marked
//!   as guessed (`text_encoding_guessed`). Control characters become spaces and runs of
//!   white space collapse (`crate::text::clean_text`), with the limits of the MusicXML path:
//!   names 60 characters, title 200, copyright 150, syllables 80, markers 40.
//! - **Names.** Per track the first track name (meta 0x03) without a channel prefix, the
//!   first instrument name (0x04, else the program name 0x08); names under a channel prefix
//!   (0x20) name that channel (format 0 files name their channels so).
//! - **Title.** The name of a note-less first track of a format 1 or 2 file unless it is a
//!   placeholder ("Untitled", "Track 3", "Sequence", "Tempo Track", ...); else the first KAR
//!   `@T` text; else the caller's default (the file stem). LilyPond's `creator:` texts are
//!   never a title; they only tell that LilyPond wrote the file ([`Texts::lilypond`]).
//! - **Copyright.** The first copyright meta (0x02) that is not the Ariolos AI marker; the
//!   marker sets [`Header::ariolos_marker`] and stays out of the header.
//! - **Lyrics.** Lyric metas (0x05); without any, the text events (0x01) of a KAR file
//!   (`@` headers left out). The word structure is read by one convention per file:
//!   [`LyricConvention::Kar`] (a syllable starting with a space, `/` or `\` starts a word),
//!   [`LyricConvention::Hyphen`] (a trailing `-`, or a lone `-` event, joins the next
//!   syllable), [`LyricConvention::MuseScore`] (a word ends with a trailing space or
//!   punctuation), else [`LyricConvention::Words`] (every syllable a word; LilyPond writes
//!   its syllables without hyphens). Events holding only separators carry no
//!   syllable: they end or join the previous one.
//! - **Markers.** Marker metas (0x06) without the duplicates MuseScore writes (the same text
//!   at the same tick); cue points and other texts are ignored.
//! - **Lyric-only tracks** belong to the note track whose onsets meet most of
//!   their syllables (within a 32nd), the nearest earlier track on a tie.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{Source, TextEvent, TextKind};
use crate::text::clean_text;

/// The copyright text that earlier versions of Ariolos wrote into MIDI files.
pub(crate) const ARIOLOS_MARKER: &str = "AI-generated (composed with Ariolos, ariolos.com).";

/// Length limits of the cleaned texts (as the MusicXML path keeps them).
pub(crate) const NAME_LIMIT: usize = 60;
pub(crate) const TITLE_LIMIT: usize = 200;
pub(crate) const COPYRIGHT_LIMIT: usize = 150;
pub(crate) const SYLLABLE_LIMIT: usize = 80;
pub(crate) const MARKER_LIMIT: usize = 40;

/// A decoded text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Decoded {
    pub text: String,
    /// Decoded as CP1252 although the bytes do not look like Latin text.
    pub guessed: bool,
}

/// UTF-8 when valid, else CP1252 (module comment).
pub(crate) fn decode(bytes: &[u8]) -> Decoded {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Decoded {
            text: s.to_string(),
            guessed: false,
        };
    }
    let guessed = bytes.windows(2).any(|w| w[0] > 0x7F && w[1] > 0x7F);
    Decoded {
        text: bytes.iter().map(|&b| cp1252(b)).collect(),
        guessed,
    }
}

/// One byte of Windows-1252; the five undefined bytes map to their C1 control characters,
/// which cleaning removes.
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{81}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{8D}',
        '\u{017D}', '\u{8F}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}',
        '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}',
        '\u{9D}', '\u{017E}', '\u{0178}',
    ];
    match b {
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

/// Decoded and cleaned to `limit` characters.
fn cleaned(e: &TextEvent, limit: usize, guessed: &mut bool) -> String {
    let d = decode(&e.bytes);
    *guessed |= d.guessed;
    clean_text(&d.text, limit)
}

// ---------------------------------------------------------------------------------------
// Names

/// The names of one track.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TrackTexts {
    /// The first track name without a channel prefix (else the first one with a prefix).
    pub name: Option<String>,
    /// The first instrument name, else the first program name.
    pub instrument: Option<String>,
    /// Track names under a channel prefix, by channel.
    pub channel_names: BTreeMap<u8, String>,
    /// Instrument (else program) names under a channel prefix, by channel.
    pub channel_instruments: BTreeMap<u8, String>,
}

/// The names of all tracks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Texts {
    pub tracks: BTreeMap<u16, TrackTexts>,
    /// The file carries LilyPond's `creator:` text.
    pub lilypond: bool,
    /// A name was decoded as a guess (`text_encoding_guessed`).
    pub guessed: bool,
}

impl Texts {
    pub(crate) fn track(&self, track: u16) -> Option<&TrackTexts> {
        self.tracks.get(&track)
    }
}

/// The names of the tracks and channels (module comment).
pub(crate) fn names(source: &Source) -> Texts {
    let mut out = Texts::default();
    let mut programs: BTreeMap<u16, String> = BTreeMap::new();
    let mut channel_programs: BTreeMap<(u16, u8), String> = BTreeMap::new();
    for e in &source.conductor.texts {
        match e.kind {
            TextKind::Text if e.bytes.starts_with(b"creator: ") => out.lilypond = true,
            TextKind::TrackName | TextKind::InstrumentName | TextKind::ProgramName => {
                let s = cleaned(e, NAME_LIMIT, &mut out.guessed);
                if s.is_empty() {
                    continue;
                }
                let t = out.tracks.entry(e.track).or_default();
                match (e.kind, e.ch) {
                    (TextKind::TrackName, None) => {
                        t.name.get_or_insert(s);
                    }
                    (TextKind::TrackName, Some(ch)) => {
                        t.channel_names.entry(ch).or_insert(s);
                    }
                    (TextKind::InstrumentName, None) => {
                        t.instrument.get_or_insert(s);
                    }
                    (TextKind::InstrumentName, Some(ch)) => {
                        t.channel_instruments.entry(ch).or_insert(s);
                    }
                    (_, None) => {
                        programs.entry(e.track).or_insert(s);
                    }
                    (_, Some(ch)) => {
                        channel_programs.entry((e.track, ch)).or_insert(s);
                    }
                }
            }
            _ => {}
        }
    }
    for (track, p) in programs {
        out.tracks
            .entry(track)
            .or_default()
            .instrument
            .get_or_insert(p);
    }
    for ((track, ch), p) in channel_programs {
        out.tracks
            .entry(track)
            .or_default()
            .channel_instruments
            .entry(ch)
            .or_insert(p);
    }
    for t in out.tracks.values_mut() {
        if t.name.is_none() {
            t.name = t.channel_names.values().next().cloned();
        }
    }
    out
}

/// Whether a name says nothing about the part: empty, or a placeholder a
/// sequencer writes ("Untitled", "Track 3", "Sequence", "Tempo Track", "MIDI 01", ...).
pub(crate) fn is_placeholder(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    let stem = lower
        .trim_end_matches(|c: char| {
            c.is_ascii_digit() || c == '#' || c == '-' || c == '_' || c == '.' || c == ' '
        })
        .trim();
    const PLACEHOLDERS: &[&str] = &[
        "",
        "untitled",
        "untitled track",
        "unnamed",
        "no name",
        "noname",
        "track",
        "new track",
        "midi track",
        "midi",
        "sequence",
        "sequenced by",
        "tempo track",
        "tempo",
        "conductor",
        "conductor track",
        "control track",
        "inst",
        "instrument",
        "staff",
        "part",
        "channel",
        "ch",
        "audio",
        "spur",
        "piste",
        "pista",
        "traccia",
        "untitled sequence",
    ];
    PLACEHOLDERS.contains(&stem)
}

// ---------------------------------------------------------------------------------------
// Header

/// The header texts of the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Header {
    pub title: Option<String>,
    pub copyright: Option<String>,
    /// The file carries the Ariolos AI marker as its copyright.
    pub ariolos_marker: bool,
    pub guessed: bool,
}

/// Title and copyright (module comment). `default_title` is the caller's fallback.
pub(crate) fn header(source: &Source, default_title: Option<&str>) -> Header {
    let c = &source.conductor;
    let mut h = Header::default();
    let first_has_notes = source.notes.iter().any(|n| n.track == 0);
    let mut title: Option<String> = None;
    if c.format != 0 && !first_has_notes {
        if let Some(e) = c
            .texts
            .iter()
            .find(|e| e.track == 0 && e.kind == TextKind::TrackName && e.ch.is_none())
        {
            let s = cleaned(e, TITLE_LIMIT, &mut h.guessed);
            if !is_placeholder(&s) {
                title = Some(s);
            }
        }
    }
    if title.is_none() {
        title = c
            .texts
            .iter()
            .filter(|e| e.kind == TextKind::Text)
            .find_map(|e| {
                let d = decode(&e.bytes);
                let rest = d.text.strip_prefix("@T")?;
                let s = clean_text(rest, TITLE_LIMIT);
                (!s.is_empty()).then(|| {
                    h.guessed |= d.guessed;
                    s
                })
            });
    }
    if title.is_none() {
        title = default_title
            .map(|t| clean_text(t, TITLE_LIMIT))
            .filter(|t| !t.is_empty());
    }
    h.title = title;
    for e in c.texts.iter().filter(|e| e.kind == TextKind::Copyright) {
        let s = cleaned(e, COPYRIGHT_LIMIT, &mut h.guessed);
        let rest = match s.strip_prefix(ARIOLOS_MARKER) {
            Some(rest) => {
                h.ariolos_marker = true;
                rest.trim().to_string()
            }
            None => s,
        };
        if h.copyright.is_none() && !rest.is_empty() {
            h.copyright = Some(rest);
        }
    }
    h
}

// ---------------------------------------------------------------------------------------
// Lyrics

/// How a file marks the words of its syllables (module comment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LyricConvention {
    Kar,
    Hyphen,
    MuseScore,
    Words,
}

/// The place of a syllable in its word (MusicXML's `syllabic` values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Syllabic {
    Single,
    Begin,
    Middle,
    End,
}

impl Syllabic {
    /// The MusicXML value, as `crate::types::Lyric::syllabic` holds it.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Syllabic::Single => "single",
            Syllabic::Begin => "begin",
            Syllabic::Middle => "middle",
            Syllabic::End => "end",
        }
    }
}

/// One syllable at the tick of its event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Syllable {
    pub tick: u64,
    pub track: u16,
    pub text: String,
    pub syllabic: Syllabic,
}

/// The syllables of a file, per track in tick order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lyrics {
    pub convention: LyricConvention,
    pub syllables: Vec<Syllable>,
    pub guessed: bool,
}

/// A raw lyric event: tick, track, decoded text.
struct Raw {
    tick: u64,
    track: u16,
    text: String,
}

/// The syllables of the file (module comment). Linear in the number of events.
pub(crate) fn lyrics(source: &Source) -> Lyrics {
    let texts = &source.conductor.texts;
    let mut guessed = false;
    let mut decode_all = |kind: TextKind, skip_at: bool| -> Vec<Raw> {
        texts
            .iter()
            .filter(|e| e.kind == kind)
            .filter_map(|e| {
                let d = decode(&e.bytes);
                if skip_at && d.text.starts_with('@') {
                    return None;
                }
                guessed |= d.guessed;
                Some(Raw {
                    tick: e.tick,
                    track: e.track,
                    text: d.text,
                })
            })
            .collect()
    };
    let mut raw = decode_all(TextKind::Lyric, false);
    if raw.is_empty() && is_kar(source) {
        // the KAR words track: the one with the most text events
        raw = decode_all(TextKind::Text, true);
        let mut per: BTreeMap<u16, usize> = BTreeMap::new();
        for r in &raw {
            *per.entry(r.track).or_default() += 1;
        }
        let words = per
            .iter()
            .max_by_key(|(t, n)| (**n, std::cmp::Reverse(**t)));
        if let Some((&track, _)) = words {
            raw.retain(|r| r.track == track);
        }
    }
    // stable by track, then tick (texts are sorted by tick)
    raw.sort_by_key(|r| r.track);
    let convention = convention(&raw);
    let mut syllables = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let track = raw[i].track;
        let end = raw[i..]
            .iter()
            .position(|r| r.track != track)
            .map_or(raw.len(), |p| i + p);
        syllables.extend(words_of(&raw[i..end], convention));
        i = end;
    }
    Lyrics {
        convention,
        syllables,
        guessed,
    }
}

/// A KAR file: its text events carry `@` headers (`@KMIDI KARAOKE FILE`, `@T`, `@L`, ...).
fn is_kar(source: &Source) -> bool {
    let mut headers = 0;
    for e in &source.conductor.texts {
        if e.kind != TextKind::Text {
            continue;
        }
        if e.bytes.len() >= 6 && e.bytes[..6].eq_ignore_ascii_case(b"@KMIDI") {
            return true;
        }
        if e.bytes.len() >= 2 && e.bytes[0] == b'@' && b"KVILTW".contains(&e.bytes[1]) {
            headers += 1;
        }
    }
    headers >= 2
}

fn is_mark(c: char) -> bool {
    c == '/' || c == '\\'
}

fn is_punct(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?')
}

/// The convention of the file's syllables (module comment), first that applies.
fn convention(raw: &[Raw]) -> LyricConvention {
    let any = |f: &dyn Fn(&str) -> bool| raw.iter().any(|r| f(&r.text));
    if any(&|t| t.starts_with(is_mark) || (t.starts_with(' ') && !t.trim().is_empty())) {
        LyricConvention::Kar
    } else if any(&|t| t.trim_end().ends_with('-')) {
        LyricConvention::Hyphen
    } else if any(&|t| t.ends_with(' ') && !t.trim().is_empty())
        && any(&|t| !t.ends_with(' ') && !t.trim().is_empty())
    {
        LyricConvention::MuseScore
    } else {
        LyricConvention::Words
    }
}

/// The syllables of one track's events under `convention`.
fn words_of(raw: &[Raw], convention: LyricConvention) -> Vec<Syllable> {
    // (tick, text, starts a word, ends a word)
    let mut items: Vec<(u64, String, bool, bool)> = Vec::new();
    for r in raw {
        let t = r.text.as_str();
        let core = t
            .trim_matches(|c: char| c.is_whitespace() || is_mark(c))
            .trim_end_matches('-')
            .trim_end();
        let text = clean_text(core, SYLLABLE_LIMIT);
        let trailing_space = t.ends_with(|c: char| c.is_whitespace());
        let hyphen = t.trim_end().ends_with('-');
        if text.is_empty() {
            // separators only: they end or join the previous syllable
            if let Some(last) = items.last_mut() {
                if hyphen {
                    last.3 = false;
                } else if trailing_space || t.contains(is_mark) {
                    last.3 = true;
                }
            }
            continue;
        }
        let (starts, ends) = match convention {
            LyricConvention::Words => (true, true),
            LyricConvention::MuseScore => (
                items.last().is_none_or(|l| l.3),
                trailing_space || text.ends_with(is_punct),
            ),
            LyricConvention::Hyphen => (items.last().is_none_or(|l| l.3), !hyphen),
            LyricConvention::Kar => {
                let lead = t.starts_with(|c: char| c.is_whitespace() || is_mark(c));
                (
                    lead || items.last().is_none_or(|l| l.3),
                    trailing_space && !hyphen,
                )
            }
        };
        // a word starts here: the previous word ended
        if starts {
            if let Some(last) = items.last_mut() {
                last.3 = true;
            }
        }
        items.push((r.tick, text, starts, ends));
    }
    let n = items.len();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let starts = k == 0 || items[k - 1].3;
        let ends = k + 1 == n || items[k].3;
        let syllabic = match (starts, ends) {
            (true, true) => Syllabic::Single,
            (true, false) => Syllabic::Begin,
            (false, false) => Syllabic::Middle,
            (false, true) => Syllabic::End,
        };
        let (tick, text, _, _) = &items[k];
        out.push(Syllable {
            tick: *tick,
            track: raw[0].track,
            text: text.clone(),
            syllabic,
        });
    }
    out
}

/// Markers (meta 0x06) by tick, without MuseScore's duplicates (module comment).
pub(crate) fn markers(source: &Source) -> Vec<(u64, String)> {
    let mut seen: BTreeSet<(u64, String)> = BTreeSet::new();
    let mut out = Vec::new();
    let mut guessed = false;
    for e in &source.conductor.texts {
        if e.kind != TextKind::Marker {
            continue;
        }
        let s = cleaned(e, MARKER_LIMIT, &mut guessed);
        if s.is_empty() || !seen.insert((e.tick, s.clone())) {
            continue;
        }
        out.push((e.tick, s));
    }
    out
}

/// For each track that carries syllables but no notes, the track among `note_tracks` whose
/// note onsets meet most of its syllables within a 32nd (ppq / 8 ticks), the nearest earlier
/// track on a tie. A lyric track no onset meets is left out (lyrics without
/// notes). `note_tracks` are the tracks of the parts.
pub(crate) fn lyric_tracks(
    source: &Source,
    lyrics: &Lyrics,
    note_tracks: &BTreeSet<u16>,
) -> BTreeMap<u16, u16> {
    let tol = u64::from(source.conductor.ppq / 8);
    let mut onsets: BTreeMap<u16, Vec<u64>> = BTreeMap::new();
    for n in &source.notes {
        if note_tracks.contains(&n.track) {
            onsets.entry(n.track).or_default().push(n.on);
        }
    }
    for v in onsets.values_mut() {
        v.sort_unstable();
        v.dedup();
    }
    let with_notes: BTreeSet<u16> = source.notes.iter().map(|n| n.track).collect();
    let mut ticks: BTreeMap<u16, Vec<u64>> = BTreeMap::new();
    for s in &lyrics.syllables {
        if !with_notes.contains(&s.track) {
            ticks.entry(s.track).or_default().push(s.tick);
        }
    }
    let mut out = BTreeMap::new();
    for (lt, ts) in &ticks {
        // more hits win; on a tie the nearest track before the lyric track, then after
        let distance = |t: u16| -> u32 {
            if t < *lt {
                u32::from(*lt - t)
            } else {
                0x1_0000 + u32::from(t - *lt)
            }
        };
        let best = onsets
            .iter()
            .map(|(nt, ons)| {
                let hits = ts
                    .iter()
                    .filter(|&&t| {
                        let i = ons.partition_point(|&o| o + tol < t);
                        ons.get(i).is_some_and(|&o| o <= t + tol)
                    })
                    .count();
                (hits, std::cmp::Reverse(distance(*nt)), *nt)
            })
            .filter(|(hits, _, _)| *hits > 0)
            .max();
        if let Some((_, _, nt)) = best {
            out.insert(*lt, nt);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_smf::{Smf, Track};
    use super::*;

    fn source(bytes: &[u8]) -> Source {
        super::super::read_source(bytes).expect("readable")
    }

    #[test]
    fn utf8_cp1252_and_guesses() {
        assert_eq!(decode("Flöte".as_bytes()).text, "Flöte");
        assert!(!decode("Flöte".as_bytes()).guessed);
        // Latin-1 / CP1252 bytes are not UTF-8
        let d = decode(b"Pian\xF6 \x80 \x93x\x94");
        assert_eq!(d.text, "Pianö € \u{201C}x\u{201D}");
        assert!(!d.guessed);
        // Shift-JIS bytes: runs above 0x7F
        let d = decode(b"\x83\x73\x83\x41\x83\x6D");
        assert!(!d.guessed, "single high bytes between ASCII are Latin-like");
        let d = decode(b"\x93\xFA\x96\x7B\x8C\xEA");
        assert!(d.guessed);
        assert_eq!(decode(b"\xEF\xBB\xBFViolin").text, "Violin");
        // control characters are cleaned where the text is used
        assert_eq!(
            clean_text(&decode(b"Vio\x00lin\x01 I ").text, 60),
            "Vio lin I"
        );
    }

    #[test]
    fn placeholders() {
        for n in [
            "",
            "  ",
            "Untitled",
            "Track 3",
            "track 12",
            "Sequence",
            "Tempo Track",
            "MIDI 01",
            "Staff-2",
            "Inst 1",
            "New Track",
        ] {
            assert!(is_placeholder(n), "{n:?}");
        }
        for n in ["Violin I", "Piano", "Voice", "Track and Field", "Bass 2"] {
            assert!(!is_placeholder(n), "{n:?}");
        }
    }

    #[test]
    fn names_by_track_and_channel_prefix() {
        let bytes = Smf::format1(480)
            .track(Track::new().name(0, "My Song").text(0, "creator: "))
            .track(
                Track::new()
                    .name(0, "Violin I")
                    .instrument(0, "violin")
                    .note(0, 480, 0, 67, 80),
            )
            .track(
                Track::new()
                    .channel_prefix(0, 1)
                    .name(0, "Flute")
                    .program_name(0, "flute")
                    .note(0, 480, 1, 72, 80)
                    .channel_prefix(480, 2)
                    .name(480, "Oboe")
                    .note(480, 480, 2, 70, 80),
            )
            .bytes();
        let t = names(&source(&bytes));
        assert!(t.lilypond && !t.guessed);
        assert_eq!(t.track(0).unwrap().name.as_deref(), Some("My Song"));
        let v = t.track(1).unwrap();
        assert_eq!(
            (v.name.as_deref(), v.instrument.as_deref()),
            (Some("Violin I"), Some("violin"))
        );
        let f = t.track(2).unwrap();
        assert_eq!(f.channel_names.get(&1).map(String::as_str), Some("Flute"));
        assert_eq!(f.channel_names.get(&2).map(String::as_str), Some("Oboe"));
        assert_eq!(
            f.channel_instruments.get(&1).map(String::as_str),
            Some("flute")
        );
        // a track named only under prefixes takes the first of them
        assert_eq!(f.name.as_deref(), Some("Flute"));
    }

    #[test]
    fn latin1_names_decode_and_shift_jis_is_reported() {
        let bytes = Smf::format0(480)
            .track(
                Track::new()
                    .text_bytes(0, 0x03, b"Pian\xE9")
                    .note(0, 480, 0, 60, 80),
            )
            .bytes();
        let t = names(&source(&bytes));
        assert_eq!(t.track(0).unwrap().name.as_deref(), Some("Piané"));
        assert!(!t.guessed);
        let bytes = Smf::format0(480)
            .track(
                Track::new()
                    .text_bytes(0, 0x03, b"\x93\xFA\x96\x7B")
                    .note(0, 480, 0, 60, 80),
            )
            .bytes();
        assert!(names(&source(&bytes)).guessed);
    }

    #[test]
    fn title_from_a_noteless_first_track_or_kar_or_default() {
        let src = |name: &str| {
            source(
                &Smf::format1(480)
                    .track(Track::new().name(0, name))
                    .track(Track::new().name(0, "Piano").note(0, 480, 0, 60, 80))
                    .bytes(),
            )
        };
        assert_eq!(
            header(&src("Sonata"), Some("file")).title.as_deref(),
            Some("Sonata")
        );
        assert_eq!(
            header(&src("Track 1"), Some("file")).title.as_deref(),
            Some("file")
        );
        assert_eq!(header(&src("Untitled"), None).title, None);
        // the first track has notes: its name is a part name
        let s = source(
            &Smf::format1(480)
                .track(Track::new().name(0, "Violin I").note(0, 480, 0, 60, 80))
                .bytes(),
        );
        assert_eq!(header(&s, Some("stem")).title.as_deref(), Some("stem"));
        // format 0: never the track name
        let s = source(
            &Smf::format0(480)
                .track(Track::new().name(0, "Piano").note(0, 480, 0, 60, 80))
                .bytes(),
        );
        assert_eq!(header(&s, Some("stem")).title.as_deref(), Some("stem"));
        // KAR title
        let s = source(
            &Smf::format1(480)
                .track(Track::new().text(0, "@KMIDI KARAOKE FILE"))
                .track(
                    Track::new()
                        .text(0, "@LENGL")
                        .text(0, "@TYellow Bird")
                        .text(0, "@TArtist")
                        .note(0, 480, 0, 60, 80),
                )
                .bytes(),
        );
        assert_eq!(
            header(&s, Some("stem")).title.as_deref(),
            Some("Yellow Bird")
        );
    }

    #[test]
    fn copyright_and_the_ariolos_marker() {
        let s = source(
            &Smf::format1(480)
                .track(
                    Track::new()
                        .copyright(0, ARIOLOS_MARKER)
                        .copyright(0, "(c) 2026 Someone"),
                )
                .track(Track::new().note(0, 480, 0, 60, 80))
                .bytes(),
        );
        let h = header(&s, None);
        assert!(h.ariolos_marker);
        assert_eq!(h.copyright.as_deref(), Some("(c) 2026 Someone"));
        let s = source(
            &Smf::format1(480)
                .track(
                    Track::new().copyright(0, "AI-generated (composed with Ariolos, ariolos.com)."),
                )
                .track(Track::new().note(0, 480, 0, 60, 80))
                .bytes(),
        );
        let h = header(&s, None);
        assert!(h.ariolos_marker && h.copyright.is_none());
        let s = source(
            &Smf::format1(480)
                .track(Track::new().copyright(0, "Public domain"))
                .track(Track::new().note(0, 480, 0, 60, 80))
                .bytes(),
        );
        let h = header(&s, None);
        assert!(!h.ariolos_marker);
        assert_eq!(h.copyright.as_deref(), Some("Public domain"));
    }

    fn lyric_source(texts: &[(u64, &str)], kind: u8) -> Source {
        let mut t = Track::new().name(0, "Voice");
        for (i, (tick, text)) in texts.iter().enumerate() {
            t = t.text_bytes(*tick, kind, text.as_bytes()).note(
                *tick,
                100,
                0,
                60 + (i % 5) as u8,
                80,
            );
        }
        source(&Smf::format1(480).track(Track::new()).track(t).bytes())
    }

    fn shape(l: &Lyrics) -> Vec<(String, &'static str)> {
        l.syllables
            .iter()
            .map(|s| (s.text.clone(), s.syllabic.as_str()))
            .collect()
    }

    fn pairs(v: &[(&str, &'static str)]) -> Vec<(String, &'static str)> {
        v.iter().map(|(a, b)| (a.to_string(), *b)).collect()
    }

    #[test]
    fn musescore_word_ends_carry_a_space() {
        let l = lyrics(&lyric_source(
            &[
                (0, "Glo"),
                (480, "ri"),
                (960, "a "),
                (1440, "in "),
                (1920, "ex"),
                (2400, "cel"),
                (2880, "sis "),
                (3360, "De"),
                (3840, "o."),
            ],
            0x05,
        ));
        assert_eq!(l.convention, LyricConvention::MuseScore);
        assert_eq!(
            shape(&l),
            pairs(&[
                ("Glo", "begin"),
                ("ri", "middle"),
                ("a", "end"),
                ("in", "single"),
                ("ex", "begin"),
                ("cel", "middle"),
                ("sis", "end"),
                ("De", "begin"),
                ("o.", "end")
            ])
        );
    }

    #[test]
    fn trailing_hyphens_and_lone_separator_events() {
        let l = lyrics(&lyric_source(
            &[
                (0, "Twin-"),
                (480, "kle"),
                (960, "twin-"),
                (1440, "kle"),
                (1920, "lit-"),
                (2400, "tle"),
            ],
            0x05,
        ));
        assert_eq!(l.convention, LyricConvention::Hyphen);
        assert_eq!(
            shape(&l),
            pairs(&[
                ("Twin", "begin"),
                ("kle", "end"),
                ("twin", "begin"),
                ("kle", "end"),
                ("lit", "begin"),
                ("tle", "end")
            ])
        );
        // "-" and " " as their own events between the syllables
        let l = lyrics(&lyric_source(
            &[
                (0, "Twin"),
                (20, "-"),
                (480, "kle"),
                (500, " "),
                (960, "star"),
            ],
            0x05,
        ));
        assert_eq!(l.convention, LyricConvention::Hyphen);
        assert_eq!(
            shape(&l),
            pairs(&[("Twin", "begin"), ("kle", "end"), ("star", "single")])
        );
    }

    #[test]
    fn kar_text_events_with_line_marks() {
        let mut t = Track::new()
            .name(0, "Words")
            .text(0, "@KMIDI KARAOKE FILE")
            .text(0, "@TSong");
        for (i, (tick, text)) in [
            (0, "\\Hap"),
            (480, "py "),
            (960, "birth"),
            (1440, "day"),
            (1920, "/to"),
            (2400, " you"),
        ]
        .iter()
        .enumerate()
        {
            t = t.text(*tick, text).note(*tick, 100, 0, 60 + i as u8, 80);
        }
        let s = source(&Smf::format1(480).track(Track::new()).track(t).bytes());
        let l = lyrics(&s);
        assert_eq!(l.convention, LyricConvention::Kar);
        assert_eq!(
            shape(&l),
            pairs(&[
                ("Hap", "begin"),
                ("py", "end"),
                ("birth", "begin"),
                ("day", "end"),
                ("to", "single"),
                ("you", "single")
            ])
        );
    }

    #[test]
    fn lilypond_syllables_are_words() {
        let l = lyrics(&lyric_source(&[(0, "Glo"), (384, "ri"), (768, "a")], 0x05));
        assert_eq!(l.convention, LyricConvention::Words);
        assert!(l.syllables.iter().all(|s| s.syllabic == Syllabic::Single));
    }

    #[test]
    fn many_lyrics_stay_linear() {
        let mut t = Track::new();
        for i in 0..100_000u64 {
            t = t.lyric(i * 10, if i % 2 == 0 { "la-" } else { "la " });
        }
        let s = source(
            &Smf::format1(480)
                .track(t)
                .track(Track::new().note(0, 480, 0, 60, 80))
                .bytes(),
        );
        let started = std::time::Instant::now();
        let l = lyrics(&s);
        assert_eq!(l.syllables.len(), 100_000);
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn markers_lose_musescore_duplicates() {
        let s = source(
            &Smf::format1(480)
                .track(
                    Track::new()
                        .marker(0, "A")
                        .marker(0, "A")
                        .marker(1920, "B")
                        .marker(1920, "B")
                        .marker(3840, "A")
                        .cue(0, "cue"),
                )
                .track(Track::new().note(0, 480, 0, 60, 80))
                .bytes(),
        );
        assert_eq!(
            markers(&s),
            vec![(0, "A".into()), (1920, "B".into()), (3840, "A".into())]
        );
    }

    #[test]
    fn lyric_only_tracks_attach_to_the_matching_note_track() {
        // LilyPond: notes in tracks 1 and 3, lyrics in tracks 2 and 4; the soprano and the
        // alto share the rhythm except one note, so each lyric track goes to its own voice
        let bytes = Smf::format1(384)
            .track(Track::new().text(0, "creator: "))
            .track(
                Track::new()
                    .name(0, "soprano:")
                    .note(0, 384, 0, 72, 80)
                    .note(384, 384, 0, 74, 80)
                    .note(768, 384, 0, 76, 80),
            )
            .track(
                Track::new()
                    .lyric(0, "Glo")
                    .lyric(384, "ri")
                    .lyric(768, "a"),
            )
            .track(
                Track::new()
                    .name(0, "alto:")
                    .note(0, 384, 1, 64, 80)
                    .note(384, 192, 1, 65, 80)
                    .note(576, 576, 1, 67, 80),
            )
            .track(
                Track::new()
                    .lyric(0, "Glo")
                    .lyric(384, "ri")
                    .lyric(576, "a"),
            )
            .track(Track::new().lyric(10_000, "lost"))
            .bytes();
        let s = source(&bytes);
        let l = lyrics(&s);
        let map = lyric_tracks(&s, &l, &[1, 3].into_iter().collect());
        assert_eq!(map, [(2, 1), (4, 3)].into_iter().collect());
    }
}
