//! What the reply says: the changes ([`Report`], `ly.*` codes), the issues of refusals and
//! strict warnings ([`Issue`]), and the facts about the result ([`facts`]: parts, staff names,
//! bar starts, stats and title, in the shapes of the MusicXML import).
//!
//! Nothing here carries free input text: codes are fixed, places and details are kept only
//! when they are short ASCII identifiers ([`identifier`]), so a reply can be logged and shown
//! without quoting the file. An issue's `what`, the refused token, is kept only as a [`token`].
//!
//! Every refusal and warning code has a [`hint`] for the composing model: one or two sentences
//! that name what is refused and what to write instead. [`message`] fills in an issue's `what`
//! and, for `music.unsupported` and the markup cases of `L1.syntax`, the fix of that token
//! ([`fix`]).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use ariolos_import::{catalogue, BarLabel, PartInfo, ReportEntry, Stats, Q};
use ariolos_lex::Class;
use ariolos_musicxml::timeline::EvKind;

use crate::emit::Emitted;
use crate::LyError;

/// Longest place (`at`), bar label or detail kept.
pub const MAX_PLACE_BYTES: usize = 64;

/// Every `ly.*` code a reply's report can hold, sorted (`tests/codes.rs` checks that each has
/// its text in the six locales).
pub const REPORT_CODES: &[&str] = &[
    "ly.absolute",
    "ly.addlyrics",
    "ly.alternative_lifted",
    "ly.assembly_named",
    "ly.bar_barchecks",
    "ly.bar_header",
    "ly.barchecks",
    "ly.barified",
    "ly.block_comment",
    "ly.blocks",
    "ly.bom",
    "ly.books_dropped",
    "ly.chord_repeat",
    "ly.commands_merged",
    "ly.comment_renumbered",
    "ly.comments_merged",
    "ly.comments_moved",
    "ly.comments_tagged",
    "ly.drum_part",
    "ly.drummode",
    "ly.drums_kit",
    "ly.drums_midi",
    "ly.duration",
    "ly.grace_braced",
    "ly.header",
    "ly.header_markup",
    "ly.heads_added",
    "ly.heads_default",
    "ly.heads_moved",
    "ly.heads_ordered",
    "ly.include_language",
    "ly.inlined",
    "ly.language",
    "ly.late_post",
    "ly.layout_removed",
    "ly.line_comment",
    "ly.lyrics",
    "ly.lyrics_alias",
    "ly.mark_markup",
    "ly.midi_channels",
    "ly.midi_default",
    "ly.midi_equalizer",
    "ly.midi_name",
    "ly.midi_unknown",
    "ly.multibar",
    "ly.piano_name",
    "ly.pickup",
    "ly.relabelled",
    "ly.relative_expanded",
    "ly.reordered",
    "ly.score_wrapped",
    "ly.scores_merged",
    "ly.section_label",
    "ly.slur_order",
    "ly.slur_removed",
    "ly.sounding",
    "ly.spelling",
    "ly.staff_added",
    "ly.staff_change",
    "ly.stream_banner",
    "ly.tagline",
    "ly.text_cresc",
    "ly.tie_removed",
    "ly.ties_split",
    "ly.title",
    "ly.transposed",
    "ly.unfolded",
    "ly.unused_removed",
    "ly.version",
    "ly.voices_filled",
    "ly.voices_split",
    "ly.volta_removed",
    "ly.with",
];

/// Every code a refusal or a strict error can carry, sorted; `unsupported:<category>` are the
/// score parser's categories.
pub const REFUSAL_CODES: &[&str] = &[
    "L1.absolute",
    "L1.bar_length",
    "L1.duration",
    "L1.late_post",
    "L1.outside_bars",
    "L1.q",
    "L1.syntax",
    "L2.verbatim",
    "L3.text_only",
    "asm.coverage",
    "asm.order",
    "asm.shape",
    "asm.streams",
    "asm.undefined",
    "asm.unreferenced",
    "bar.differs",
    "bar.grouping",
    "bar.labels",
    "bar.placement",
    "bar_length",
    "barcheck",
    "book",
    "clef.differs",
    "clef.unknown",
    "comment.place",
    "context",
    "cross_bar",
    "directive",
    "drummode",
    "drums.voice",
    "file.blocks",
    "file.forbidden",
    "file.header",
    "file.order",
    "file.score",
    "file.version",
    "header.collision",
    "header.field",
    "header.markup",
    "helper",
    "include",
    "inline",
    "inst.gm",
    "key.differs",
    "layout.block",
    "layout.lilypond",
    "layout.override",
    "lyrics.addlyrics",
    "lyrics.form",
    "lyrics.inline",
    "lyrics.split",
    "mark.differs",
    "mark.markup",
    "meaning.notation",
    "meaning.sound",
    "midi.channels",
    "music.beam",
    "music.breath_post",
    "music.side",
    "music.spanner",
    "music.tie",
    "music.unattached",
    "music.unsupported",
    "name.keyword",
    "name.shape",
    "no_score",
    "ottava.differs",
    "ottava.level",
    "part.conflict",
    "part.markup",
    "part.with",
    "piano.midi",
    "piano.name",
    "pickup",
    "pitch_function",
    "poly.count",
    "relative.reference",
    "repeat.alternative",
    "repeat.bounds",
    "repeat.kind",
    "repeat.tremolo",
    "repeat.volta",
    "scheme",
    "score.music",
    "score_music",
    "scores",
    "self_check.fixpoint",
    "self_check.print",
    "self_check.strict",
    "set.midpiece",
    "staff.change",
    "staff.context",
    "staff.kind",
    "string.newline",
    "tempo.differs",
    "text.cresc",
    "text_only",
    "time.differs",
    "transposition",
    "unsupported:duplicate_bar",
    "unsupported:language",
    "unsupported:malformed",
    "unsupported:no_language",
    "unsupported:too_deep",
    "unsupported:too_large",
    "unsupported:unbalanced",
    "unsupported:unrepresentable",
    "unsupported:unterminated",
    "unverifiable",
];

/// All non-blocking strict warnings, sorted.
pub const WARNING_CODES: &[&str] = &[
    "bar.rest",
    "clef.octave",
    "label.group",
    "label.missing",
    "lyrics.count",
];

/// `s` when it is an identifier a reply may carry: 1 to [`MAX_PLACE_BYTES`] bytes of ASCII
/// letters, digits and `. _ - \ : / >` (`upper.5`, `\dynamicDown`, `mel.3>4`). Anything else
/// could be text of the file.
pub fn identifier(s: &str) -> Option<&str> {
    let ok = !s.is_empty()
        && s.len() <= MAX_PLACE_BYTES
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-\\:/>".contains(&b));
    ok.then_some(s)
}

/// `s` when it may stand as an issue's `what`: an [`identifier`], or one with `*`, `^`, `'`,
/// `,`, `<`, `!`, `(` and `)` besides, so a duration factor, an octave clef, a pitch, a hairpin
/// or a slur end shows as written (`*3/2`, `treble^15`, `cqs''`, `\<`, `)`). No space, quote or
/// brace: a token of the notation, never free text.
pub fn token(s: &str) -> Option<&str> {
    let ok = !s.is_empty()
        && s.len() <= MAX_PLACE_BYTES
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-\\:/>*^',<!()".contains(&b));
    ok.then_some(s)
}

/// One refusal, strict error or strict warning: a fixed code, the 1-based line in the text it
/// was found in, the place (`stream.label`, a context id or a variable name) and the refused
/// token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// A fixed code (`scheme`, `relative.reference`, `unsupported:language`, `asm.coverage`,
    /// `engrave.front.repeat`, ...), never input text.
    pub code: String,
    pub line: Option<u32>,
    pub at: Option<String>,
    /// What was refused, as written (`\longa`, `soprano`, `ChordNames`), or a key of [`FIX_KEYS`]
    /// for a refusal of a form rather than a word (`key:accidentals`). Kept only as a [`token`]. The import's
    /// reply leaves it out (its readers take `at`, `code`, `line` only); `json::strict` writes it
    /// when present.
    pub what: Option<String>,
    /// The message of this one occurrence where `explain.rs` can say more than the hint of the
    /// code. Fixed text, numbers and tokens only, never free text of the file.
    pub detail: Option<String>,
}

impl Issue {
    /// An issue with code `code`, which must be a fixed identifier (checked in debug builds).
    pub fn new(code: &str) -> Issue {
        debug_assert!(
            code.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:".contains(&b)),
            "issue codes are fixed identifiers: {code}"
        );
        debug_assert!(
            REFUSAL_CODES.binary_search(&code).is_ok()
                || WARNING_CODES.binary_search(&code).is_ok()
                || code.starts_with("engrave."),
            "issue code not listed in REFUSAL_CODES or WARNING_CODES: {code}"
        );
        Issue {
            code: code.to_string(),
            line: None,
            at: None,
            what: None,
            detail: None,
        }
    }

    /// With the 1-based line.
    pub fn line(mut self, line: u32) -> Issue {
        self.line = Some(line);
        self
    }

    /// With the place, kept only when it is an [`identifier`].
    pub fn at(mut self, place: &str) -> Issue {
        self.at = identifier(place).map(str::to_string);
        self
    }

    /// With the refused token, kept only when it is a [`token`].
    pub fn what(mut self, what: &str) -> Issue {
        self.what = token(what).map(str::to_string);
        self
    }

    /// With a message of its own (see [`Issue::detail`]).
    pub(crate) fn detail(mut self, text: String) -> Issue {
        self.detail = Some(text).filter(|t| !t.is_empty());
        self
    }
}

// ---- hints ---------------------------------------------------------------------------------------

/// The hint of every refusal and warning code, by code: one or two sentences for the composing
/// model that name what is refused and what to write instead. `{what}` stands only at the start
/// of a sentence; [`message`] fills it with the issue's `what`, or with "This".
const HINTS: &[(&str, &str)] = &[
    (
        "L1.absolute",
        r#"Write every pitch in absolute octaves at sounding pitch: no \relative, \fixed, \transpose or \transposition."#,
    ),
    (
        "L1.bar_length",
        r#"The bar does not last as long as its \time (or its \partial for bar 0). Make the durations of every voice add up to exactly one bar."#,
    ),
    (
        "L1.duration",
        r#"Write a duration on every note, rest, chord and spacer (c'4 d'4, not c'4 d'), a value from 1 to 128 with dots."#,
    ),
    (
        "L1.late_post",
        r#"Write a mark directly after its note (c'4\p), not after a bar check or a command."#,
    ),
    (
        "L1.outside_bars",
        r#"Write notes only in bar variables (upper.1 = { … }); assemblies and \score hold bar references and changes, never notes."#,
    ),
    (
        "L1.q",
        r#"Write the chord again instead of q: <c' e' g'>4 <c' e' g'>4."#,
    ),
    (
        "L1.syntax",
        r#"{what} is a spelling Ariolos notation does not allow. Write the one form the notation gives, such as \tuplet 3/2 { … }, \grace { … }, -. for \staccato and \bar "||" for \section."#,
    ),
    (
        "L2.verbatim",
        r#"{what} is a setting Ariolos notation does not use (\override, \set, \tweak, \once or markup); remove it, the layout is automatic."#,
    ),
    (
        "L3.text_only",
        r#"This bar cannot be read note by note. Write plain notes, chords, rests, tuplets, grace groups and << { } \\ { } >> voices of plain music, with no music function or context inside."#,
    ),
    (
        "asm.coverage",
        r#"Every assembly references one bar of its stream for every measure, from the first to the last; write the missing bar or remove the extra one."#,
    ),
    (
        "asm.order",
        r#"Reference each bar once and in rising order, and write the same repeats in every assembly."#,
    ),
    (
        "asm.shape",
        r#"An assembly is one { } of its own stream's bar references, each followed by |, after the head [\voiceOne] \clef [\key] \time [\tempo] [\mark \default or \sectionLabel] [\partial]. Write nothing after the end bar line and no music in the assembly."#,
    ),
    (
        "asm.streams",
        r#"Show each stream once and each assembly with its own stream's bars only; streams that share a staff stand each in \new Voice = "name" \name inside << >>, and a drum staff shows one stream."#,
    ),
    (
        "asm.undefined",
        r#"A reference names no bar or variable that exists; define that bar or correct the name."#,
    ),
    (
        "asm.unreferenced",
        r#"A bar, stream or assembly is never shown; reference the bar in its assembly and show the assembly in \score, or remove it."#,
    ),
    (
        "bar.differs",
        r#"All staves give the same bar line at the same moment; write the \bar in every assembly."#,
    ),
    (
        "bar.grouping",
        r#"Write the bar variables of one measure together, the streams in the same order in every measure."#,
    ),
    (
        "bar.labels",
        r#"Number the bars 1, 2, 3 and so on (0 only for a pickup), each once and rising by one."#,
    ),
    (
        "bar.placement",
        r#"{what} stands in the wrong place. Write changes in the assemblies before the bar reference (\key, \time, \bar and repeats in every assembly, \tempo and marks in the first one only); inside a bar a \clef or \tempo follows its first note, while \ottava stands where the staff level changes and only \ottava #0 can follow the last note of the piece."#,
    ),
    (
        "bar_length",
        r#"Write one bar per bar variable; split music that crosses a bar line at it and tie the parts."#,
    ),
    (
        "barcheck",
        r#"A bar check falls off the bar line; correct the durations so that every bar adds up."#,
    ),
    ("book", r#"Write one \score, without \book or \bookpart."#),
    (
        "clef.differs",
        r#"Two streams of one staff give different clefs at the same moment; write the same \clef in each."#,
    ),
    (
        "clef.unknown",
        r#"{what} is not a clef of Ariolos notation. Write one of treble, bass, alto, tenor, soprano, mezzosoprano, baritone, varbaritone, subbass, french, "treble_8", "bass_8", "treble^8", "bass^8" or percussion."#,
    ),
    (
        "comment.place",
        r#"Write comments as % lines outside the bars' braces, with no %{ %} blocks and no %@ after code."#,
    ),
    (
        "context",
        r#"Write \new Staff (or another \new context) with an assembly instead of \context."#,
    ),
    (
        "cross_bar",
        r#"A note, chord or tuplet crosses a bar line; split it at the bar line and tie the parts."#,
    ),
    (
        "directive",
        r#"Remove commands that load files or links (\epsfile, \image, \with-url, \verbatim-file)."#,
    ),
    (
        "drummode",
        r#"{what} is not a drum name. Write General MIDI drum names such as bd, sn, hh, hho, cymc, cymr and tomh in a drum bar (\drummode), and pitches in a pitched bar."#,
    ),
    (
        "drums.voice",
        r#"A drum staff shows one drum stream (\new DrumStaff \drumsPart); write its two voices inside the bars: \drummode { << { hh8 … } \\ { bd4 … } >> }."#,
    ),
    (
        "file.blocks",
        r#"Write only \layout {} and \midi {}, both empty, after the music in \score; no \paper or other blocks."#,
    ),
    (
        "file.forbidden",
        r#"{what} is not allowed. Write only bar variables, lyric variables, assemblies and one \score: no helper variables, top-level music or markup, page breaks or variable references inside a bar."#,
    ),
    (
        "file.header",
        r#"Write one top-level \header of plain one-line strings (title, composer and the other fields) with tagline = ##f."#,
    ),
    (
        "file.order",
        r#"Write the file in this order: \version, \language, \header, bars, lyric variables, assemblies, \score."#,
    ),
    (
        "file.score",
        r#"Write exactly one \score, last, with one music expression and then \layout {} and \midi {}; every stream is shown by a staff, and a \new Voice stands inside its \new Staff."#,
    ),
    ("file.version", r#"Begin the file with \version "2.26.0"."#),
    (
        "header.collision",
        r#"Two headers give one field different values; keep one \header with one value per field."#,
    ),
    (
        "header.field",
        r#"Remove header fields other than title, subtitle, subsubtitle, composer, arranger, poet, opus, piece, meter, dedication, copyright and tagline."#,
    ),
    (
        "header.markup",
        r#"Write header fields as plain strings, title = "…", not as \markup."#,
    ),
    (
        "helper",
        r#"Write a helper's content where it is used: changes in the assemblies, notes in the bars."#,
    ),
    (
        "include",
        r#"Write everything in the one file, without \include."#,
    ),
    (
        "inline",
        r#"Write the music in bar variables, one per bar, and reference them from an assembly."#,
    ),
    (
        "inst.gm",
        r#"Give every pitched part an exact lowercase General MIDI name in its \with (midiInstrument = "cello"); a drum part takes none."#,
    ),
    (
        "key.differs",
        r#"Staves give different keys at the same moment; write the same \key in every pitched assembly at that bar line."#,
    ),
    (
        "layout.block",
        r#"Leave \layout {} and \midi {} empty and write no \paper: page and sound settings are not part of Ariolos notation."#,
    ),
    (
        "layout.lilypond",
        r#"{what} controls LilyPond layout, so omit it. Write only the music; Ariolos sets the page itself."#,
    ),
    (
        "layout.override",
        r#"Remove \override and \revert: the layout is automatic."#,
    ),
    (
        "lyrics.addlyrics",
        r#"Write \new Lyrics \lyricsto "voice" \verse after the staff that holds \new Voice = "voice", not \addlyrics."#,
    ),
    (
        "lyrics.form",
        r#"A verse holds syllables, --, __, _, elisions, verse numbers and ignoreMelismata settings. {what} is not allowed there; write two words on one note in quotes ("che a") or with an elision (che~a), a verse number as \set stanza = "1." before a syllable, and ignoreMelismata as ##t or ##f."#,
    ),
    (
        "lyrics.inline",
        r#"Write the lyrics in a variable, verse = \lyricmode { … }, and show it with \new Lyrics \lyricsto "voice" \verse."#,
    ),
    (
        "lyrics.split",
        r#"A verse follows one voice, so the bars of that voice may not split into << \\ >> voices; give the sung line a stream of its own."#,
    ),
    (
        "mark.differs",
        r#"{what} disagrees with the other marks at its bar line. Write the marks of a bar line once, in the first stream's assembly, with at most one \jump, \fine, \segnoMark and \codaMark there; another assembly writes none there or the same ones in the same order."#,
    ),
    (
        "mark.markup",
        r#"{what} is not allowed in the text of a mark. Write the text of \textMark, \textEndMark or \jump as a string or a styled text (\jump \markup { \bold "D.S." \italic "al Coda" }), a rehearsal mark as \mark \default and a section name as \sectionLabel "Chorus"."#,
    ),
    (
        "meaning.notation",
        r#"A drum staff takes no \clef other than percussion, no \key and no \ottava, so remove them. In an imported file the converted text would not read like the original; write that passage more plainly."#,
    ),
    (
        "meaning.sound",
        r#"The converted text would not sound like the original; write that passage more plainly."#,
    ),
    (
        "midi.channels",
        r#"Remove the MIDI channel mapping: every staff gets its own channel."#,
    ),
    (
        "music.beam",
        r#"Write each beam [ ] in one bar and voice on notes or chords of an eighth or shorter, with one beam instruction per note, no rest or \noBeam inside, and separate brackets for grace groups. Without brackets the notes are beamed by the meter unless \autoBeamOff is active."#,
    ),
    (
        "music.breath_post",
        r#"Put no mark on \breathe or \caesura; write it on the note before them."#,
    ),
    (
        "music.side",
        r#"{what} takes no side. Write it without ^ or _, which choose a side for articulations, fingerings, texts, slur, phrasing-slur and trill-span starts, ties and half ties."#,
    ),
    (
        "music.spanner",
        r#"Pair slurs and trill spans in written order within one voice; put trill marks after a note or whole chord, not a rest, spacer or single chord head. Write \glissando between consecutive single pitched notes of that voice (not drums) and \sustainOff only after \sustainOn."#,
    ),
    (
        "music.tie",
        r#"A tie joins two main notes of the same pitch (c'2~ c'4); remove a tie on a rest, one from or into a grace note, and one that reaches no equal note."#,
    ),
    (
        "music.unattached",
        r#"Write a mark right after the note or rest it belongs to: no articulation on a spacer s, no fingering on s or R, and \breathe or \caesura only after a note or rest of its voice in the bar."#,
    ),
    (
        "music.unsupported",
        r#"{what} is not part of Ariolos notation."#,
    ),
    (
        "name.keyword",
        r#"A variable is named like a keyword or a note (s, a, es, r, R, q, drums, lyrics); use a compound name such as drumsPart or verseWords."#,
    ),
    (
        "name.shape",
        r#"Use names of ASCII letters (upper, violinOne) and bar labels that are decimal numbers (upper.12)."#,
    ),
    (
        "no_score",
        r#"End the file with one \score { … \layout {} \midi {} }."#,
    ),
    (
        "ottava.differs",
        r#"Two streams of one staff give different \ottava at the same moment. Write the same \ottava in each."#,
    ),
    (
        "ottava.level",
        r#"Write \ottava #1 for 8va, #2 for 15ma, #-1 for 8vb, #-2 for 15mb and #0 to end it; no other level exists."#,
    ),
    (
        "part.conflict",
        r#"A staff's \with and \set disagree; give each name and the instrument once, in \with."#,
    ),
    (
        "part.markup",
        r#"Write staff names and the instrument as plain strings in \with: instrumentName = "Violin"."#,
    ),
    (
        "part.with",
        r#"Write in \with only instrumentName, shortInstrumentName and midiInstrument as plain strings; a piano's inner staves, groups and drum staves take no midiInstrument."#,
    ),
    (
        "piano.midi",
        r#"Give a piano one instrument: write midiInstrument once, on the PianoStaff."#,
    ),
    (
        "piano.name",
        r#"Name a piano on its PianoStaff only, not on the inner staves."#,
    ),
    (
        "pickup",
        r#"Write \partial once, in the assembly head before bar 0, no longer than a bar: \partial 4 then \upper.0 |."#,
    ),
    (
        "pitch_function",
        r#"Write the transposed notes out instead of \transpose."#,
    ),
    (
        "poly.count",
        r#"Write two to four voices in << { } \\ { } >>; put more on another staff."#,
    ),
    (
        "relative.reference",
        r#"Write absolute pitches instead of \relative or \fixed."#,
    ),
    (
        "repeat.alternative",
        r#"Write \alternative right after its \repeat volta, with at most as many endings as the count. The repeated bars stand in the \repeat, every ending holds bar references, and a repeat with endings stands in no ending of another."#,
    ),
    (
        "repeat.bounds",
        r#"A repeat body and its endings hold only bar references; move the \bar or the change after the repeat."#,
    ),
    (
        "repeat.kind",
        r#"Only \repeat volta N { ... } in an assembly. Write other repeats out bar by bar."#,
    ),
    (
        "repeat.tremolo",
        r#"Write a tremolo as a number after the duration (c'4:16) or as \repeat tremolo N { c'16 e'16 }: one or two undotted notes or chords of equal length, an eighth or shorter, that add up to one note value. A tremolo goes on no rest and no grace note."#,
    ),
    (
        "repeat.volta",
        r#"\repeat volta takes a count from 2 to 999: \repeat volta 2 { ... }. Do not write \volta; the endings are numbered from \alternative."#,
    ),
    (
        "scheme",
        r#"Remove Scheme code (#( … ), $( … )); the only Scheme value is ##f in tagline."#,
    ),
    (
        "score.music",
        r#"Write one music expression in \score: wrap the staves in << >>."#,
    ),
    (
        "score_music",
        r#"A staff shows one stream; give the other part a stream and a staff of its own."#,
    ),
    ("scores", r#"Write exactly one \score."#),
    (
        "self_check.fixpoint",
        r#"The converter cannot write this file back the same way, a limit of the converter; write the passage more plainly."#,
    ),
    (
        "self_check.print",
        r#"The converter cannot print this file back, a limit of the converter; write the passage more plainly."#,
    ),
    (
        "self_check.strict",
        r#"The Ariolos engraver cannot read this, although the other checks accept it. Write the place named here more plainly, with the forms of the notation only."#,
    ),
    (
        "set.midpiece",
        r#"Set an instrument and its names once, in the part's \with; for another instrument write a part of its own."#,
    ),
    (
        "staff.change",
        r#"\change Staff moves notes to the other staff of a PianoStaff or GrandStaff with two named staves. Every bar ends on its own staff: close it with \change Staff back."#,
    ),
    (
        "staff.context",
        r#"{what} is not a context of Ariolos notation; use Staff, DrumStaff, PianoStaff, GrandStaff, StaffGroup, ChoirStaff, Voice or Lyrics. Write chord symbols as text above the notes and dynamics on the notes of the staff."#,
    ),
    (
        "staff.kind",
        r#"Use \new Staff: tablature and early-music staves are not part of Ariolos notation."#,
    ),
    (
        "string.newline",
        r#"A text runs over the end of its line. Close it with " on the same line."#,
    ),
    (
        "tempo.differs",
        r#"Different tempo marks at the same moment; write one \tempo there, in the first stream only."#,
    ),
    (
        "text.cresc",
        r#"Write \cresc or \dim on the note and end it with the next dynamic, not "cresc." as text."#,
    ),
    (
        "text_only",
        r#"This music cannot be read note by note; write plain notes, chords, rests, tuplets and grace groups in each bar."#,
    ),
    (
        "time.differs",
        r#"Different time signatures at the same moment; write the same \time in every assembly at that bar line."#,
    ),
    (
        "transposition",
        r#"Write every staff at sounding pitch, without \transposition or \transpose."#,
    ),
    (
        "unsupported:duplicate_bar",
        r#"A bar variable is defined twice; keep one definition per stream and bar."#,
    ),
    (
        "unsupported:language",
        r#"Write \language "english" once, before the music, and english note names (cs, bf)."#,
    ),
    (
        "unsupported:malformed",
        r#"This music cannot be read; check its braces and spelling against the notation."#,
    ),
    (
        "unsupported:no_language",
        r#"Write \language "english" before the first music."#,
    ),
    (
        "unsupported:too_deep",
        r#"The music nests too deeply; write it with fewer nested groups."#,
    ),
    (
        "unsupported:too_large",
        r#"The file is too large; split the piece into shorter files."#,
    ),
    (
        "unsupported:unbalanced",
        r#"A closing brace or bracket closes nothing; remove it or add its opening one."#,
    ),
    (
        "unsupported:unrepresentable",
        r#"A value Ariolos notation cannot hold, such as an extreme note length; write a plainer value."#,
    ),
    (
        "unsupported:unterminated",
        r#"A brace, bracket or string is never closed; close it."#,
    ),
    (
        "unverifiable",
        r#"The converted file could not be checked against the original; write the passage more plainly."#,
    ),
    // Warnings.
    (
        "bar.rest",
        r#"Write a silent bar as one R of the bar length (R1, R2.), not as several rests."#,
    ),
    (
        "clef.octave",
        r#"A contrabass reads \clef "bass_8"; write it in the assembly head."#,
    ),
    (
        "label.group",
        r#"Leave StaffGroup and ChoirStaff unnamed and name their staves instead."#,
    ),
    (
        "label.missing",
        r#"With two or more parts, give every part instrumentName and shortInstrumentName in its \with."#,
    ),
    (
        "lyrics.count",
        r#"The verse and its voice differ in length: write one syllable for each sung note, and _ for a note without one. A note tied into, a note in a slur after its first, a rest and a grace note take no syllable."#,
    ),
];

/// The hint of `code`: what is refused and what to write instead, with `{what}` where the
/// issue's `what` goes. `None` for a code with no hint (`engrave.*`).
pub fn hint(code: &str) -> Option<&'static str> {
    HINTS.iter().find(|(c, _)| *c == code).map(|&(_, h)| h)
}

/// The messages of refusals of a form rather than a word, by the key the check gives as `what`
/// (`music.unsupported`, `lyrics.form`). The text stands for the whole message: it says what is
/// refused itself.
pub const FIX_KEYS: &[(&str, &str)] = &[
    (
        "alternative:nested",
        r"A repeat with endings stands in the repeated music of another repeat, not inside one of its endings; inside an ending, write its passes out as plain bars, each bar played a bar variable of its own.",
    ),
    (
        "arpeggio:rest",
        r"An \arpeggio stands beside the heads of a chord or note; remove it from the rest or spacer.",
    ),
    (
        "bar:context",
        r"A bar holds music only; write \new contexts and lyrics in \score, and the music of each stream in its own bars.",
    ),
    (
        "bar:mode",
        r"Write \drummode only around a whole drum bar, dr.1 = \drummode { bd4 sn4 bd4 sn4 }; no other mode stands in a bar.",
    ),
    (
        "bar:string",
        r#"Write \bar "||" for a double bar line and \bar "|." for the final one; repeat signs come from \repeat volta, plain bar lines from the | after each bar reference."#,
    ),
    (
        "barcheck:bar",
        r"Write no | inside a bar: the | follows each bar reference in the assembly (\mel.1 | \mel.2 |).",
    ),
    (
        "beam:boundary",
        r#"Close every manual beam with ] in the same bar and voice branch, or within the same grace group; keep simultaneous voice groups and tremolo repeats outside the brackets."#,
    ),
    (
        "beam:chord",
        r#"Write [, ] or \noBeam after the whole chord's duration, outside its < > pitches."#,
    ),
    (
        "beam:event",
        r#"Write only one beam instruction on each note or chord: [, ] or \noBeam; put the next beam's opening bracket on its next note."#,
    ),
    (
        "beam:nobeam",
        r#"Move \noBeam outside the manual beam, or close the beam on the preceding note and open another after it."#,
    ),
    (
        "beam:note",
        r#"Write manual beams only around notes or chords of an eighth or shorter, keeping rests, spacers, longer notes and tremolo repeats outside the brackets."#,
    ),
    (
        "beam:pair",
        r#"Close each [ with one following ] in the same bar and voice; do not nest beams or close a beam that has not opened."#,
    ),
    (
        "beam:setting",
        r#"Write \autoBeamOff or \autoBeamOn in the assembly or directly in the bar, outside tuplets, grace groups and << \\ >> voice branches."#,
    ),
    (
        "breath:place",
        r"Write one \breathe or \caesura in the bar, right after the note, chord or rest it follows in the same voice: not first in a bar or in a << \\ >> voice, and not after s, R or a grace note.",
    ),
    (
        "change:clef",
        r#"The \clef or \ottava stands where this stream is on the other staff; write it in the stream of that staff, or before the \change Staff."#,
    ),
    (
        "change:group",
        r#"Write \change Staff before or after the grace group or the \repeat tremolo, not inside it."#,
    ),
    (
        "change:rest",
        r#"R fills a bar of the stream's own staff; remove the \change Staff, or write a rest r on the other staff."#,
    ),
    (
        "change:staves",
        r#"\change Staff moves a stream between the two staves of a PianoStaff or GrandStaff; name both, \new Staff = "upper" \upper and \new Staff = "lower" \lower, and keep it out of pedal streams, drum staves and voices with lyrics."#,
    ),
    (
        "coda:third",
        r#"Write \codaMark \default, or the number 1 or 2; a piece has at most two coda signs, so write the words as text after the second."#,
    ),
    (
        "context:nested",
        r"A staff holds its streams and their \new Voice contexts, and a voice holds one stream; write every staff and group directly in the << >> of \score or of its group.",
    ),
    (
        "drums:drum_staff",
        r"A drum staff shows drum bars, dr.1 = \drummode { bd4 sn4 bd4 sn4 }; write pitched music on a \new Staff.",
    ),
    (
        "drums:pitched_staff",
        r"Drum bars (\drummode) stand only on a drum staff; write \new DrumStaff for their stream.",
    ),
    (
        "fine:bar",
        r#"\fine draws its own final bar line; write \fine there without \bar "||", or \bar "||" without \fine."#,
    ),
    (
        "finger:form",
        r#"\finger takes one to five digits as a string, \finger "4-5"; write any other fingering as a digit after the note (c'4-3) or as text."#,
    ),
    (
        "finger:place",
        r#"Write \finger after its note, c''8\finger "4-5", not before it."#,
    ),
    (
        "grace:braces",
        r"Write grace notes in braces: \grace { c''16 d''16 }.",
    ),
    (
        "grace:nested",
        r#"A grace group holds plain notes and chords; write one \grace { … } with no grace group or << \\ >> voices inside."#,
    ),
    (
        "group:empty",
        r"A staff group holds at least one staff; write its \new Staff contexts inside the group's << >>, or remove the group.",
    ),
    (
        "half-tie:place",
        r"Write \repeatTie or \laissezVibrer after a note or chord's duration, or after a pitch inside the chord; each mark belongs to the preceding head or whole chord.",
    ),
    (
        "half-tie:rest",
        r"Write \repeatTie or \laissezVibrer only on a note or chord, or on a pitch inside a chord; remove the mark from the rest or spacer because it has no sounding head to attach to.",
    ),
    (
        "key:accidentals",
        r#"This key needs more than seven sharps or flats; write the enharmonic key (gf major, not fs major)."#,
    ),
    (
        "key:mode",
        r"Write \key with one of the modes \major, \minor, \ionian, \dorian, \phrygian, \lydian, \mixolydian, \aeolian or \locrian: \key d \dorian.",
    ),
    (
        "key:tonic",
        r"Write the note of a \key as a small english note name before its mode: \key c \major, \key bf \major, \key fs \minor.",
    ),
    (
        "label:string",
        r#"Write a section name as one plain string: \sectionLabel "Chorus"."#,
    ),
    (
        "lyrics:barcheck",
        r"Remove the | from the verse; each syllable goes to the next sung note by itself.",
    ),
    (
        "lyrics:duration",
        r#"Write no duration on a syllable: under \lyricsto each syllable takes the length of its note (Sing, not Sing4)."#,
    ),
    (
        "lyrics:ignore-melismata",
        r#"Write \set ignoreMelismata = ##t to give each sung note its own syllable, and = ##f or \unset ignoreMelismata to restore melismas; use only these boolean values, with the optional Lyrics. prefix."#,
    ),
    (
        "lyrics:inline",
        r#"Write the syllables in a variable, verse = \lyricmode { … }, and show it with \new Lyrics \lyricsto "voice" \verse after its staff."#,
    ),
    (
        "lyrics:place",
        r#"Write \new Lyrics \lyricsto "voice" \verse directly after the \new Staff that holds \new Voice = "voice", in the same << >>, with the syllables in verse = \lyricmode { … }."#,
    ),
    (
        "lyrics:stanza",
        r#"Write a verse number as \set stanza = "1." with a plain string before a nonempty syllable; a label with no following syllable is not allowed."#,
    ),
    (
        "lyrics:tilde",
        r#"Write an elision between nonempty text parts (che~a), with no ~ at either end and no empty or blank part between two ~ signs."#,
    ),
    (
        "lyrics:voice",
        r#"Name in \lyricsto a voice that a staff before it holds: \new Staff << \new Voice = "voice" \mel >> \new Lyrics \lyricsto "voice" \verse."#,
    ),
    (
        "mark:bar",
        r#"Write \textMark, \textEndMark, \jump, \fine, \segnoMark and \codaMark in the assembly between two bar references, not inside a bar: \mel.4 | \jump "D.C. al Fine" \mel.5 |."#,
    ),
    (
        "mark:edge",
        r#"\textEndMark, \jump, \fine and \codaMark end the bar before them, so write them after a bar reference; \textMark and \segnoMark start the bar after them, so write them before one."#,
    ),
    (
        "mark:form",
        r#"Write a rehearsal mark as \mark \default and a section name as \sectionLabel "Chorus"."#,
    ),
    (
        "mark:one",
        r#"A bar line takes either \mark \default or \sectionLabel "…", not both; write one of them there and the other at another bar line."#,
    ),
    (
        "mark:text",
        r#"Write the text of \textMark, \textEndMark and \jump as a string with a word in it or as a styled text: \jump "D.C. al Fine", \textMark \markup { \bold "Trio" }."#,
    ),
    (
        "markup:runs",
        r#"Write a text as quoted strings and words in braces, \italic or \bold before the item it styles: ^\markup { \bold "Solo" \italic "dolce" }."#,
    ),
    (
        "markup:scheme",
        r#"A word with # or $ in a text is Scheme; write the text as a quoted string, ^"F# major" or ^\markup { \italic "F# major" }."#,
    ),
    (
        "pedal:close",
        r"\sustainOff releases a pedal that is not down; write \sustainOn on an earlier note of the staff, or remove it.",
    ),
    (
        "pedal:note",
        r#"The pedal stream holds only spacers with \sustainOn and \sustainOff; write the notes in the left hand's stream."#,
    ),
    (
        "poly:nested",
        r"Write no << \\ >> inside a voice of << \\ >>: a bar holds one level of two to four voices.",
    ),
    (
        "poly:separator",
        r"Separate the voices of a bar with \\, << { … } \\ { … } >>; for notes struck together write a chord, <c' e'>4.",
    ),
    (
        "repeat:shared",
        r"Two repeats here share a start or closing sign; write a bar of the outer repeat before or after the inner one, or write the inner repeat's passes out as plain bars, a bar variable for each bar played.",
    ),
    (
        "segno:third",
        r#"Write \segnoMark \default, or the number 1 or 2; a piece has at most two segno signs, so write the words as text after the second."#,
    ),
    (
        "slur:close",
        r"A slur ends in this bar that no note of this voice opened; write its start on an earlier note, c'4( d'4) or c'4\( d'4\), or remove the end.",
    ),
    (
        "slur:open",
        r"A slur starts in this bar and never ends; write its end on a following note of the same voice, c'4( d'4) or c'4\( d'4\), or remove the start.",
    ),
    (
        "slur:order",
        r"The slurs in this bar do not pair; close each ( with ) and each \( with \) in the same voice, on a following note and before the next one of its kind opens; a slur that starts inside << { … } \\ { … } >> ends inside it.",
    ),
    (
        "stanza:music",
        r"A verse number is no music: remove \set stanza from the bar.",
    ),
    (
        "tempo:form",
        r#"Write \tempo 4 = 72, \tempo 4 = 60-70 or \tempo "Andante": a plain note value with a number above 0, or a text that holds a word."#,
    ),
    (
        "tempo:markup",
        r#"Write a tempo text as a plain string, alone or with its number: \tempo "Andante" or \tempo "Allegro" 4 = 120."#,
    ),
    (
        "tempo:reversed",
        r#"Write a tempo range with the lower number first, \tempo 4 = 60-70, or one number, \tempo 4 = 60."#,
    ),
    (
        "text:cresc",
        r#"Write \cresc or \dim on the note and end it with the next dynamic, not "cresc." as text."#,
    ),
    (
        "tie:grace",
        r"A grace note takes no tie, none from it, not even to its main note, and none into it from the note before; remove the tie: c''4 \grace { c''8 } c''4.",
    ),
    (
        "tie:spelling",
        r"A tie joins two notes spelled the same; write the tied note as the note it is tied from, fs''2~ fs''2, not fs''2~ gf''2.",
    ),
    (
        "tie:staff",
        r#"A tie stays on one staff; write both tied notes before or both after the \change Staff."#,
    ),
    (
        "time:form",
        r#"Write \time 3/4 or \time 2,2,3 7/8: a numerator from 1 to 256 over 1, 2, 4 and so on up to 128, the groups adding up to the numerator."#,
    ),
    (
        "trill:staff",
        r#"A trill line stays on one staff; write \stopTrillSpan on a note before the \change Staff."#,
    ),
    (
        "tuplet:span",
        r"Write \tuplet 3/2 { … } around each group; the span form \tuplet 3/2 4 { … } is not part of Ariolos notation.",
    ),
    (
        "voices:roles",
        r"Give each sounding voice a different \voiceOne to \voiceFour role, or omit all roles to use their written order on the staff; keep at most four sounding voices per staff.",
    ),
];

/// The fix for a refused token `what`: for `music.unsupported` (`\longa`, a script or dynamic
/// name, a quarter-tone note, a `*n/d` factor, a string number, ...) and for `L1.syntax` (a
/// markup command such as `\small` or `\column`, a spelling such as `\cr` or `\section`). One
/// sentence. `None` when the token has no fix of its own: then a `music.unsupported` message
/// says "Remove it.", an `L1.syntax` message for a markup command says to write plain text.
pub fn fix(what: &str) -> Option<String> {
    let fixed = |s: &str| Some(s.to_string());
    match what {
        r"\longa" | r"\maxima" => return fixed("Write tied breves."),
        r"\afterGrace" => return fixed(r"Write \grace { … } before the next note."),
        r"\harmonic" => return fixed(r"Write \flageolet."),
        // Pedal marks stand below the staff.
        r"\unaCorda" => return fixed(r#"Write it as text, _"una corda"."#),
        r"\treCorde" => return fixed(r#"Write it as text, _"tre corde"."#),
        r"\sostenutoOn" | r"\sostenutoOff" => {
            return fixed(
                r#"Write the sostenuto pedal as text, _"sost. ped." where it goes down and _"*" where it comes up."#,
            )
        }
        r"\rightHandFinger" => {
            return fixed(
                r#"Write a fingering digit after the note (c'4-3) or \finger "4-5" for a finger change."#,
            )
        }
        r"\startTextSpan" | r"\stopTextSpan" => {
            return fixed(r"Write the text on the first note, or \cresc, \dim.")
        }
        r"\melisma" | r"\melismaEnd" => {
            return fixed("Write a slur or a tie over the notes of one syllable.")
        }
        r"\cadenzaOn" | r"\cadenzaOff" => {
            return fixed(r"Write the passage in bars with a fitting \time.")
        }
        r"\volta" => return fixed(r"The endings are numbered from \alternative; remove \volta."),
        r"\sforzato" => return Some(scripts_fix()),
        // `L1.syntax`: spellings of another form.
        r"\cr" | r"\decr" => {
            return fixed(
                r"Write \< for a crescendo hairpin and \> for a decrescendo, ended by \! or the next dynamic.",
            )
        }
        r"\endcr" | r"\enddecr" => return fixed(r"End a hairpin with \! or the next dynamic."),
        r"\section" => return fixed(r#"Write \bar "||" in the assembly after the bar reference."#),
        r"\context" => {
            return fixed(r"Write \new Staff, or another \new context, instead of \context.")
        }
        r"\addlyrics" => {
            return fixed(
                r#"Write \new Lyrics \lyricsto "voice" \verse after the staff that holds \new Voice = "voice"."#,
            )
        }
        // Markup (`L1.syntax`).
        r"\tiny" | r"\teeny" | r"\small" | r"\normalsize" | r"\large" | r"\huge" | r"\fontsize"
        | r"\larger" | r"\smaller" | r"\abs-fontsize" | r"\magnify" => {
            return fixed("Remove the size; text has one size.")
        }
        r"\column" | r"\center-column" | r"\left-column" | r"\right-column" => {
            return fixed(r#"Write two texts on the note: ^"a" ^"b"."#)
        }
        r"\concat" => return fixed("Write the text as one string."),
        r"\musicglyph" => {
            return fixed(r"Use the script or mark itself (\segno, \coda, \fermata) or plain text.")
        }
        r"\dynamic" => {
            return fixed(
                r#"Write the dynamic and the word apart: \p _\markup { \italic "sub." }."#,
            )
        }
        _ => {}
    }
    if what.starts_with('*') {
        return fixed(
            r"Write the note with its real length or a \tuplet; a factor stands only on R (R1*5/4) and on a spacer s.",
        );
    }
    if quarter_tone(what) {
        return fixed("Use the nearest semitone (cs, cf).");
    }
    if let Some(digits) = what.strip_prefix('-') {
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return fixed("Write one fingering digit from 0 to 9 after the note: c'4-3.");
        }
    }
    let name = what.strip_prefix('\\')?;
    if !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) {
        return fixed("Remove the string number; write the string as text.");
    }
    // The word written on a note: a name of LilyPond's scripts or of its dynamics.
    let toks = ariolos_lex::tokenize(&format!("{{ c'4{what} }}"));
    let word = toks.iter().find(|t| t.text == what)?;
    if word.is(Class::Articulation) {
        return Some(scripts_fix());
    }
    // A hairpin end is no dynamic the notation lists.
    let end = matches!(
        word.name(),
        "endcr" | "enddecr" | "endcresc" | "enddim" | "enddecresc"
    );
    if !word.is(Class::Dynamic) || end {
        return None;
    }
    // From soft to loud, then the accents; any other listed name after them.
    const ORDER: &[&str] = &[
        "ppppp", "pppp", "ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "ffff", "fffff", "fp",
        "sf", "sfz", "sff", "sfp", "sp", "spp", "fz", "rfz", "n",
    ];
    let list = crate::strict::V1_DYNAMICS;
    let ordered = ORDER.iter().filter(|d| list.contains(d));
    let rest = list.iter().filter(|d| !ORDER.contains(d));
    let all: Vec<String> = ordered.chain(rest).map(|d| format!(r"\{d}")).collect();
    Some(format!("Use one of: {}.", all.join(" ")))
}

/// "Use one of: " and the scripts the gate accepts, each in its one spelling: the shorthands
/// first (`-. -- -> -^ -! -_ -+`), then the names (`\fermata`).
fn scripts_fix() -> String {
    const SHORT: &[&str] = &[
        "staccato",
        "tenuto",
        "accent",
        "marcato",
        "staccatissimo",
        "portato",
        "stopped",
    ];
    let accepted = |n: &&&str| crate::strict::V1_ARTICULATIONS.contains(n);
    let short = SHORT
        .iter()
        .filter(accepted)
        .filter_map(|n| ariolos_score::vocab::abbreviation_for(n).map(|a| format!("-{a}")));
    let named = crate::strict::V1_ARTICULATIONS
        .iter()
        .filter(accepted)
        .filter(|n| ariolos_score::vocab::abbreviation_for(n).is_none())
        .map(|n| format!(r"\{n}"));
    let all: Vec<String> = short.chain(named).collect();
    format!("Use one of: {}.", all.join(" "))
}

/// A quarter-tone note name (`cqs`, `btqf`): a step and a suffix with a quarter.
fn quarter_tone(what: &str) -> bool {
    let name = what.trim_end_matches(['\'', ',']);
    let mut chars = name.chars();
    chars.next().is_some_and(|step| ('a'..='g').contains(&step))
        && matches!(chars.as_str(), "qs" | "qf" | "tqs" | "tqf")
}

/// The second sentence of an `L1.syntax` message for a markup command with no [`fix`].
const PLAIN_TEXT: &str = r#"Write the text as a plain string, ^"text", or styled, ^\markup { \italic "text" } or ^\markup { \bold "text" }."#;

/// The message of an issue for the composing model, one or two sentences: its own `detail`, else its code's [`hint`]
/// with `what` filled in (or "This" without one). For `music.unsupported` the [`fix`] of
/// `what` follows ("Remove it." when there is none). For `L1.syntax` with a `what` the first
/// sentence names it (as a markup command when it is one) and its fix replaces the hint's
/// generic second sentence. A key of [`FIX_KEYS`] as `what` is the whole message. `None` for a
/// code with no hint.
pub fn message(issue: &Issue) -> Option<String> {
    if let Some(text) = &issue.detail {
        return Some(text.clone());
    }
    let what = issue.what.as_deref();
    let hint = hint(&issue.code)?;
    if let Some(&(_, text)) = what.and_then(|w| FIX_KEYS.iter().find(|(k, _)| *k == w)) {
        return Some(text.to_string());
    }
    let mut text = fill(hint, what);
    match (issue.code.as_str(), what) {
        ("bar.placement", Some(w @ (r"\key" | r"\time"))) => {
            text = format!(
                r"{w} stands inside a bar. Write it in every assembly before the bar where it changes: \mel.4 | {w} … \mel.5 |."
            );
        }
        ("bar.placement", Some(r"\bar")) => {
            text = r#"\bar stands inside a bar. Write it in every assembly after the bar it ends: \mel.4 | \bar "||" \mel.5 |."#.into();
        }
        ("bar.placement", Some(r"\partial")) => {
            text = r"\partial stands inside a bar. Write it in the head of every assembly, before the pickup bar: \partial 4 \mel.0 |.".into();
        }
        ("music.spanner", Some(r"\glissando")) => {
            text = r"Write \glissando once between consecutive single pitched notes of the same voice, for example c'2\glissando g'2.".into();
        }
        ("music.spanner", Some(r"\startTrillSpan" | r"\stopTrillSpan")) => {
            text = r"Put \startTrillSpan on a note or whole chord and \stopTrillSpan on a following note or chord in the same voice. Close the first trill before starting another.".into();
        }
        ("layout.lilypond", Some(w)) => {
            let name = w.trim_start_matches('\\');
            let second = if ["stem", "shift", "mergeDifferently", "oneVoice"]
                .iter()
                .any(|p| name.starts_with(p))
            {
                r"For two voices put \voiceOne and \voiceTwo in the assembly heads or use << { } \\ { } >> in the bar."
            } else if name.starts_with("slur") || name.starts_with("phrasingSlur") {
                "Set the side of one slur where it starts: c'4^( d'4) above or c'4_( d'4) below."
            } else if name.starts_with("tie") {
                "Set the side of one tie with ^~ or _~ on its note."
            } else {
                return Some(text);
            };
            text = format!("{w} controls LilyPond layout, so omit it. {second}");
        }
        ("music.unsupported", w) => {
            text.push(' ');
            text.push_str(w.and_then(fix).as_deref().unwrap_or("Remove it."));
        }
        ("L1.syntax", Some(w)) => {
            let markup = markup_command(w);
            let second = match fix(w) {
                Some(f) => f,
                None if markup => PLAIN_TEXT.to_string(),
                None => return Some(text),
            };
            let first = if markup {
                format!("{w} is a markup command Ariolos notation does not allow.")
            } else {
                text.split_once(". ")
                    .map_or(text.clone(), |(first, _)| format!("{first}."))
            };
            text = format!("{first} {second}");
        }
        _ => {}
    }
    Some(text)
}

/// `what` is a markup command of LilyPond (`\small`, `\box`): a word of the lexer's lists of
/// the commands `\markup` reads, those of the current LilyPond and those only older files use.
fn markup_command(what: &str) -> bool {
    const LISTS: [&str; 2] = [
        include_str!("../../ariolos-lex/words/markup_commands.txt"),
        include_str!("../../ariolos-lex/words/own_earlier_markup_commands.txt"),
    ];
    let Some(name) = what.strip_prefix('\\') else {
        return false;
    };
    LISTS
        .iter()
        .flat_map(|list| list.lines())
        .filter(|l| !l.starts_with('#'))
        .any(|l| l.split_whitespace().next() == Some(name))
}

/// `hint` with `{what}` replaced by `what`, or by "This" when there is none.
fn fill(hint: &str, what: Option<&str>) -> String {
    hint.replace("{what}", what.unwrap_or("This"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Entry {
    count: usize,
    bars: Vec<String>,
    /// `bars` as a set: a long piece adds a bar per measure.
    seen: std::collections::HashSet<String>,
    details: Vec<String>,
}

/// The changes a transform made, by `ly.*` code: how often, in which bars, and up to 8
/// details (identifiers such as a command or a variable name). Besides the entries it keeps,
/// for the meaning check only, where each removed direction command acted ([`Removed`]), the
/// section labels that lost their bold, the crescendo texts written as commands
/// ([`CrescText`]), the staves written at sounding pitch ([`Sounding`]), the bars whose slurs
/// were written as LilyPond engraves them ([`SlurBar`]), the parts written as drums
/// ([`DrumPart`]) and the drum parts whose `midiInstrument` went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    items: BTreeMap<String, Entry>,
    removed: Vec<Removed>,
    unbolded: Vec<String>,
    cresc: Vec<CrescText>,
    sounding: Vec<Sounding>,
    slur_bars: Vec<SlurBar>,
    drum_parts: Vec<DrumPart>,
    drum_programs: Vec<String>,
}

/// A bar in which the transform `slurs` removed a slur post-event LilyPond does not engrave
/// or wrote a slur's end before a start at one note (`ly.slur_removed`, `ly.slur_order`):
/// bar `label` of `stream`. The meaning check compares the slurs of that bar, in the staves
/// that show `stream`, as LilyPond engraves them on both sides, nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlurBar {
    pub stream: String,
    pub label: String,
}

/// A pitched staff the transform `parts` wrote as a drum staff (`ly.drum_part`): its
/// `streams`, whose notes all had the pitch `pitch` (MIDI key) and are now the drum `drum`.
/// The meaning check lets that part be a drum part without clef and key and those heads be
/// that drum, in its staff only; its MIDI track may play the drum's key on the drum channel
/// with the same timing and velocities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumPart {
    pub streams: Vec<String>,
    pub pitch: u8,
    pub drum: String,
}

/// A "cresc." or "dim." text the transform `spelling` wrote as `\cresc` or `\dim`
/// (`ly.text_cresc`): in bar `label` of `stream`, ended in bar `until`. The meaning check lets
/// the result add the command's dash start where both sides show the word and its dash end
/// at the next ending in the staves that show `stream`, nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrescText {
    pub stream: String,
    pub label: String,
    pub until: String,
    /// The text was upright: the command's word prints in italic.
    pub italic: bool,
}

/// Streams the transform `pitch` wrote at sounding pitch for a `\transposition`
/// (`ly.sounding`). The meaning check reads the original's staves that show them at sounding
/// pitch (and their clefs an octave lower for an octave transposition), no others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sounding {
    pub streams: Vec<String>,
}

/// A direction command the transform `layout` removed, and where it acted: in the staves that
/// show `streams`, from the start of bar `from` (the first bar when `None`) to the end. The
/// meaning check excuses the stems (`\stem…`) or the placement of directions (`\dynamic…`,
/// `\textSpanner…`) only there, so one removed command does not switch the comparison off for
/// the whole score. Not part of the reply: the entry `ly.layout_removed` reports the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    /// The command with its backslash (`\dynamicDown`).
    pub command: String,
    /// Stream names (bar variables `stream.label`).
    pub streams: Vec<String>,
    /// A bar label of the result.
    pub from: Option<String>,
}

/// Bar labels as in the MusicXML import's report: decimal labels first, by value; others after,
/// in byte order; equal values keep their order.
fn bar_order(a: &String, b: &String) -> Ordering {
    let key = |s: &String| {
        if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) {
            (0, s.trim_start_matches('0').to_string())
        } else {
            (1, s.clone())
        }
    };
    let (ka, kb) = (key(a), key(b));
    match (ka.0, kb.0) {
        (0, 0) => ka.1.len().cmp(&kb.1.len()).then_with(|| ka.1.cmp(&kb.1)),
        _ => ka.cmp(&kb),
    }
}

impl Report {
    pub fn new() -> Report {
        Report::default()
    }

    /// Counts one change of `code` (a fixed `ly.*` code) in `bar` (a label) with `detail`.
    /// A bar or detail that is not an [`identifier`] is left out.
    pub fn add(&mut self, code: &str, bar: Option<&str>, detail: Option<&str>) {
        debug_assert!(
            REPORT_CODES.binary_search(&code).is_ok(),
            "report code not listed in REPORT_CODES: {code}"
        );
        debug_assert!(bar.is_none_or(|b| identifier(b).is_some()), "bar {bar:?}");
        debug_assert!(
            detail.is_none_or(|d| identifier(d).is_some()),
            "detail {detail:?}"
        );
        let e = self.items.entry(code.to_string()).or_default();
        e.count += 1;
        if let Some(bar) = bar.and_then(identifier) {
            if e.seen.insert(bar.to_string()) {
                e.bars.push(bar.to_string());
            }
        }
        if let Some(detail) = detail.and_then(identifier) {
            if e.details.len() < 8 && !e.details.iter().any(|d| d == detail) {
                e.details.push(detail.to_string());
            }
        }
    }

    /// Counts one change of `code` over several bars with several details (see
    /// [`Report::add`]).
    pub fn add_details(&mut self, code: &str, bars: &[&str], details: &[&str]) {
        self.add(code, bars.first().copied(), details.first().copied());
        let e = self.items.get_mut(code).expect("just added");
        for b in bars.iter().skip(1).filter_map(|b| identifier(b)) {
            if e.seen.insert(b.to_string()) {
                e.bars.push(b.to_string());
            }
        }
        for d in details.iter().skip(1).filter_map(|d| identifier(d)) {
            if e.details.len() < 8 && !e.details.iter().any(|x| x == d) {
                e.details.push(d.to_string());
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Records a section label whose `\bold` went (`ly.mark_markup`): the meaning check lets
    /// one bold rehearsal mark of this text stand for it.
    pub fn label_unbolded(&mut self, text: &str) {
        self.unbolded.push(text.to_string());
    }

    /// The texts of the section labels that lost their bold, one per label.
    pub fn unbolded_labels(&self) -> &[String] {
        &self.unbolded
    }

    /// Records a crescendo text written as a command (see [`CrescText`]).
    pub fn cresc_written(&mut self, c: CrescText) {
        self.cresc.push(c);
    }

    pub fn cresc_texts(&self) -> &[CrescText] {
        &self.cresc
    }

    /// Records streams written at sounding pitch (see [`Sounding`]).
    pub fn sounding(&mut self, s: Sounding) {
        self.sounding.push(s);
    }

    pub fn sounding_streams(&self) -> &[Sounding] {
        &self.sounding
    }

    /// Records a bar whose slurs were written as LilyPond engraves them (see [`SlurBar`]).
    pub fn slur_bar(&mut self, b: SlurBar) {
        if !self.slur_bars.contains(&b) {
            self.slur_bars.push(b);
        }
    }

    pub fn slur_bars(&self) -> &[SlurBar] {
        &self.slur_bars
    }

    /// Records a staff written as drums (see [`DrumPart`]).
    pub fn drum_part(&mut self, d: DrumPart) {
        self.drum_parts.push(d);
    }

    pub fn drum_parts(&self) -> &[DrumPart] {
        &self.drum_parts
    }

    /// Records a drum part, by a stream it shows, whose `midiInstrument` went
    /// (`ly.drums_midi`): our tools play a drum part on the drum channel whatever it names,
    /// so the meaning check leaves that part's program out.
    pub fn drum_program_removed(&mut self, stream: &str) {
        self.drum_programs.push(stream.to_string());
    }

    pub fn drum_programs_removed(&self) -> &[String] {
        &self.drum_programs
    }

    /// Whether `code` was reported (the meaning check allows some differences only with their
    /// report entry).
    pub fn has(&self, code: &str) -> bool {
        self.items.contains_key(code)
    }

    /// Records where a removed direction command acted (see [`Removed`]).
    pub fn direction_removed(&mut self, removed: Removed) {
        if !self.removed.contains(&removed) {
            self.removed.push(removed);
        }
    }

    /// The removed direction commands, in the order recorded.
    pub fn removed_directions(&self) -> &[Removed] {
        &self.removed
    }

    /// The entries by code, bars in label order.
    pub fn entries(&self) -> Vec<ReportEntry> {
        self.items
            .iter()
            .map(|(code, e)| {
                let mut bars = e.bars.clone();
                bars.sort_by(bar_order);
                ReportEntry {
                    code: code.clone(),
                    count: e.count,
                    bars: bars.into_iter().map(BarLabel::Label).collect(),
                    details: e.details.clone(),
                }
            })
            .collect()
    }
}

/// The reply's facts about the result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The header's title as plain text, when it has one.
    pub title: Option<String>,
    pub parts: Vec<PartInfo>,
    pub staff_parts: BTreeMap<String, String>,
    pub bar_starts: Vec<(String, Q)>,
    pub stats: Stats,
}

/// The facts, read from the interpretation of the result (`interpret_source`). Parts are
/// `P1`, `P2`, ... in score order; `instrument` is the `midiInstrument` (LilyPond's
/// `acoustic grand` when there is none, `drums` for a drum part), `program` its zero-based
/// catalogue program; `notes` counts sounding heads, grace notes and tied continuations
/// left out. Bar starts carry the model's labels when the model and the measure grid have the
/// same number of measures (always, for a strict result), else the grid's numbers.
pub fn facts(out: &Emitted) -> Result<Facts, LyError> {
    let it = ariolos_musicxml::interpret_source(&out.text)
        .map_err(|_| crate::Issue::new("unverifiable"))?;
    let tl = &it.timeline;
    let title = tl
        .header
        .fields
        .iter()
        .find(|(name, _)| name == "title")
        .map(|(_, runs)| runs.iter().map(|r| r.text.as_str()).collect::<String>())
        .filter(|t| !t.is_empty());
    let mut notes = vec![0usize; tl.parts.len()];
    for v in tl.voices.iter().filter(|v| !v.null) {
        for ev in &v.events {
            if let EvKind::Note(heads) = &ev.kind {
                if ev.grace.is_none() && !ev.continuation {
                    if let Some(n) = notes.get_mut(v.part) {
                        *n += heads.len();
                    }
                }
            }
        }
    }
    let parts: Vec<PartInfo> = tl
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let instrument = if p.drum {
                catalogue::DRUMS.to_string()
            } else {
                p.midi
                    .clone()
                    .unwrap_or_else(|| "acoustic grand".to_string())
            };
            let program = if p.drum {
                None
            } else {
                catalogue::program_of(&instrument)
            };
            let name = p.name.clone().unwrap_or_default();
            let label = if name.is_empty() {
                catalogue::label(&instrument)
            } else {
                name.clone()
            };
            PartInfo {
                id: format!("P{}", i + 1),
                name,
                suggested: instrument.clone(),
                instrument,
                program,
                percussion: p.drum,
                staves: p.staves.len() as i64,
                notes: notes[i],
                label,
            }
        })
        .collect();
    let staff_parts = tl
        .staves
        .iter()
        .filter_map(|s| Some((s.name.clone()?, format!("P{}", s.part + 1))))
        .collect();
    let labels: Vec<&str> = out
        .parsed
        .score
        .measures
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    let same_grid = labels.len() == it.measures.len();
    let bar_starts = it
        .measures
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let label = if same_grid {
                labels[k].to_string()
            } else {
                m.number.to_string()
            };
            (label, Q::new(m.start.num(), m.start.den()))
        })
        .collect();
    let stats = Stats {
        parts: parts.len(),
        bars: it.measures.len(),
        notes: notes.iter().sum(),
    };
    Ok(Facts {
        title,
        parts,
        staff_parts,
        bar_starts,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_lists_are_sorted_and_unique() {
        for list in [REPORT_CODES, REFUSAL_CODES, WARNING_CODES] {
            assert!(list.windows(2).all(|w| w[0] < w[1]), "{list:?}");
        }
        assert!(REPORT_CODES.iter().all(|c| c.starts_with("ly.")));
        for c in REFUSAL_CODES.iter().chain(WARNING_CODES) {
            assert!(!c.starts_with("ly.") && !c.starts_with("engrave."), "{c}");
            assert!(
                !WARNING_CODES.contains(c) || !REFUSAL_CODES.contains(c),
                "{c}"
            );
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "not listed")]
    fn an_unlisted_issue_code_is_a_bug() {
        let _ = Issue::new("no.such_code");
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "not listed")]
    fn an_unlisted_report_code_is_a_bug() {
        Report::new().add("ly.no_such_code", None, None);
    }

    #[test]
    fn identifiers_are_short_ascii_names() {
        for ok in ["upper.5", "\\dynamicDown", "mel.3>4", "RH", "a_b-c:d/e"] {
            assert_eq!(identifier(ok), Some(ok));
        }
        let long = "x".repeat(MAX_PLACE_BYTES + 1);
        for bad in ["", "two words", "\"q\"", "é", "a{b", long.as_str()] {
            assert_eq!(identifier(bad), None, "{bad}");
        }
        assert_eq!(Issue::new("scheme").at("not a place").at, None);
        assert_eq!(Issue::new("scheme").at("upper.5").line(3).line, Some(3));
    }

    #[test]
    fn every_listed_code_has_one_hint() {
        let hinted: Vec<&str> = HINTS.iter().map(|(c, _)| *c).collect();
        let mut listed: Vec<&str> = REFUSAL_CODES.iter().chain(WARNING_CODES).copied().collect();
        let mut sorted = hinted.clone();
        sorted.sort_unstable();
        listed.sort_unstable();
        assert_eq!(sorted, listed);
        sorted.dedup();
        assert_eq!(sorted.len(), hinted.len(), "a code with two hints");
        let mut keys: Vec<&str> = FIX_KEYS.iter().map(|(k, _)| *k).collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{keys:?}");
        keys.retain(|k| identifier(k) != Some(*k));
        assert!(keys.is_empty(), "{keys:?}");
    }

    #[test]
    fn what_keeps_tokens_of_the_notation_only() {
        for ok in [
            "\\longa",
            "*3/2",
            "treble^15",
            "cqs''",
            "bf,",
            "ChordNames",
            "\\<",
            "\\!",
            ")",
            "-10",
        ] {
            assert_eq!(token(ok), Some(ok));
            let issue = Issue::new("music.unsupported").what(ok);
            assert_eq!(issue.what.as_deref(), Some(ok));
        }
        for bad in ["", "\"treble^15\"", "two words", "{x}", "é"] {
            assert_eq!(token(bad), None, "{bad}");
        }
        assert_eq!(Issue::new("scheme").what, None);
    }

    #[test]
    fn messages_fill_in_what_and_the_fix() {
        let m = |code: &str, what: Option<&str>| {
            let mut i = Issue::new(code);
            if let Some(w) = what {
                i = i.what(w);
            }
            message(&i).unwrap()
        };
        assert_eq!(
            m("music.unsupported", Some("\\longa")),
            "\\longa is not part of Ariolos notation. Write tied breves."
        );
        assert_eq!(
            m("music.unsupported", Some("\\fooBar")),
            "\\fooBar is not part of Ariolos notation. Remove it."
        );
        assert_eq!(
            m("music.unsupported", None),
            "This is not part of Ariolos notation. Remove it."
        );
        assert!(
            m("music.unsupported", Some("cqs''")).ends_with("Use the nearest semitone (cs, cf).")
        );
        assert!(m("music.unsupported", Some("\\3")).ends_with("write the string as text."));
        assert!(m("music.unsupported", Some("*3/2")).contains("\\tuplet"));
        assert!(m("music.unsupported", Some("key:accidentals")).starts_with("This key needs"));
        let script = m("music.unsupported", Some("\\heel"));
        assert!(
            script.contains("Use one of: -. ") && script.contains("\\fermata"),
            "{script}"
        );
        assert!(
            script.contains("\\open ")
                && script.contains("\\prallup ")
                && !script.contains("\\staccato"),
            "{script}"
        );
        assert_eq!(
            m("L1.syntax", Some("\\small")),
            "\\small is a markup command Ariolos notation does not allow. Remove the size; text has one size."
        );
        assert_eq!(
            m("L1.syntax", Some("\\box")),
            format!("\\box is a markup command Ariolos notation does not allow. {PLAIN_TEXT}")
        );
        // A markup command only older LilyPond files use is named as one too.
        for old in ["\\medium", "\\roman", "\\text"] {
            assert_eq!(
                m("L1.syntax", Some(old)),
                format!("{old} is a markup command Ariolos notation does not allow. {PLAIN_TEXT}")
            );
        }
        assert!(m("L1.syntax", Some("\\cr")).starts_with("\\cr is a spelling Ariolos notation"));
        assert!(m("L1.syntax", Some("\\cr")).ends_with("or the next dynamic."));
        // A dynamic outside the list is named with the list; a hairpin end is not.
        assert!(fix("\\fffff").is_some_and(|f| f.starts_with("Use one of: \\ppppp")));
        for end in ["\\endcresc", "\\enddim", "\\enddecresc"] {
            assert_eq!(fix(end), None, "{end}");
        }
        assert_eq!(m("L1.syntax", None), fill(hint("L1.syntax").unwrap(), None));
        assert!(m("music.unsupported", Some("\\treCorde")).ends_with(r#"_"tre corde"."#));
        assert!(m("music.unsupported", Some("-10")).ends_with("after the note: c'4-3."));
        // A key of `FIX_KEYS` is the whole message, whatever the code.
        assert!(m("lyrics.form", Some("lyrics:duration")).starts_with("Write no duration"));
        assert!(m("lyrics.form", Some("\\skip")).contains("\\skip is not allowed there"));
        // The modes `key:mode` names are the gate's.
        let modes = m("music.unsupported", Some("key:mode"));
        let words: Vec<&str> = modes
            .split(|c: char| !(c.is_ascii_alphabetic() || c == '\\'))
            .collect();
        for mode in crate::strict::V1_MODES {
            assert!(
                words.contains(&format!("\\{mode}").as_str()),
                "{mode}: {modes}"
            );
        }
        assert_eq!(m("bar.rest", None), hint("bar.rest").unwrap());
        assert!(m("clef.unknown", Some("soprano_8")).starts_with("soprano_8 is not a clef"));
        assert_eq!(hint("engrave.front.post"), None);
    }

    #[test]
    fn entries_count_and_sort_bars_numerically() {
        let mut r = Report::new();
        for bar in ["10", "2", "pickup", "2"] {
            r.add("ly.layout_removed", Some(bar), Some("\\break"));
        }
        r.add("ly.duration", None, None);
        let list = r.entries();
        assert_eq!(list[0].code, "ly.duration");
        assert_eq!(list[1].count, 4);
        let bars: Vec<_> = list[1].bars.clone();
        assert_eq!(
            bars,
            ["2", "10", "pickup"].map(|s| BarLabel::Label(s.to_string()))
        );
        assert_eq!(list[1].details, ["\\break"]);
        assert!(r.has("ly.duration") && !r.has("ly.version"));
    }
}
