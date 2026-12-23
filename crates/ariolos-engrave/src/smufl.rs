//! SMuFL glyph names and code points used by the engraver.
//!
//! The code points are the official ones from SMuFL's `glyphnames.json` (W3C Music Notation
//! Community Group, `w3c-cg/smufl`). `font::tests` checks every entry against the font:
//! the glyph must exist at that code point and its outline must fill the box that the font
//! metadata gives for that glyph name, which would fail for a wrong code point.
//!
//! Glyph origin and orientation follow SMuFL: the origin is on the baseline, noteheads and
//! accidentals are registered as if on the bottom staff line, 1 staff space = 0.25 em.

/// One list is the single source of the constants and of [`GLYPHS`].
macro_rules! glyphs {
    ($($(#[$m:meta])* $name:literal $konst:ident = $code:literal;)*) => {
        $($(#[$m])* pub const $konst: u32 = $code;)*
        /// Every glyph above as (SMuFL name as it appears in the font metadata, code point).
        pub const GLYPHS: &[(&str, u32)] = &[$(($name, $konst),)*];
    };
}

glyphs! {
    // Connections between words sung on the same note, below their baseline.
    "lyricsElisionNarrow" LYRICS_ELISION_NARROW = 0xE550;
    "lyricsElision" LYRICS_ELISION = 0xE551;
    // Noteheads.
    "noteheadDoubleWhole" NOTEHEAD_DOUBLE_WHOLE = 0xE0A0;
    "noteheadWhole" NOTEHEAD_WHOLE = 0xE0A2;
    "noteheadHalf" NOTEHEAD_HALF = 0xE0A3;
    "noteheadBlack" NOTEHEAD_BLACK = 0xE0A4;
    "noteheadXDoubleWhole" NOTEHEAD_X_DOUBLE_WHOLE = 0xE0A6;
    "noteheadXWhole" NOTEHEAD_X_WHOLE = 0xE0A7;
    "noteheadXHalf" NOTEHEAD_X_HALF = 0xE0A8;
    "noteheadXBlack" NOTEHEAD_X_BLACK = 0xE0A9;
    // Drum noteheads (`notation::HeadStyle`): circled cross, triangle, diamond.
    "noteheadCircleXWhole" NOTEHEAD_CIRCLE_X_WHOLE = 0xE0B1;
    "noteheadCircleXHalf" NOTEHEAD_CIRCLE_X_HALF = 0xE0B2;
    "noteheadCircleX" NOTEHEAD_CIRCLE_X = 0xE0B3;
    "noteheadTriangleUpWhole" NOTEHEAD_TRIANGLE_UP_WHOLE = 0xE0BB;
    "noteheadTriangleUpHalf" NOTEHEAD_TRIANGLE_UP_HALF = 0xE0BC;
    "noteheadTriangleUpBlack" NOTEHEAD_TRIANGLE_UP_BLACK = 0xE0BE;
    "noteheadDiamondWhole" NOTEHEAD_DIAMOND_WHOLE = 0xE0D8;
    "noteheadDiamondHalf" NOTEHEAD_DIAMOND_HALF = 0xE0D9;
    "noteheadDiamondBlack" NOTEHEAD_DIAMOND_BLACK = 0xE0DB;

    // Rests; the H-bar pieces draw a multi-measure rest.
    "restDoubleWhole" REST_DOUBLE_WHOLE = 0xE4E2;
    "restWhole" REST_WHOLE = 0xE4E3;
    "restHalf" REST_HALF = 0xE4E4;
    "restQuarter" REST_QUARTER = 0xE4E5;
    "rest8th" REST_8TH = 0xE4E6;
    "rest16th" REST_16TH = 0xE4E7;
    "rest32nd" REST_32ND = 0xE4E8;
    "rest64th" REST_64TH = 0xE4E9;
    "rest128th" REST_128TH = 0xE4EA;
    "restHBar" REST_H_BAR = 0xE4EE;
    "restHBarLeft" REST_H_BAR_LEFT = 0xE4EF;
    "restHBarMiddle" REST_H_BAR_MIDDLE = 0xE4F0;
    "restHBarRight" REST_H_BAR_RIGHT = 0xE4F1;
    // Whole and half rest with a short ledger line, for rests outside the staff.
    "restWholeLegerLine" REST_WHOLE_LEGER_LINE = 0xE4F4;
    "restHalfLegerLine" REST_HALF_LEGER_LINE = 0xE4F5;

    // Flags (y = 0 is the end of a stem of normal length).
    "flag8thUp" FLAG_8TH_UP = 0xE240;
    "flag8thDown" FLAG_8TH_DOWN = 0xE241;
    "flag16thUp" FLAG_16TH_UP = 0xE242;
    "flag16thDown" FLAG_16TH_DOWN = 0xE243;
    "flag32ndUp" FLAG_32ND_UP = 0xE244;
    "flag32ndDown" FLAG_32ND_DOWN = 0xE245;
    "flag64thUp" FLAG_64TH_UP = 0xE246;
    "flag64thDown" FLAG_64TH_DOWN = 0xE247;
    "flag128thUp" FLAG_128TH_UP = 0xE248;
    "flag128thDown" FLAG_128TH_DOWN = 0xE249;

    // Accidentals.
    "accidentalNatural" ACCIDENTAL_NATURAL = 0xE261;
    "accidentalSharp" ACCIDENTAL_SHARP = 0xE262;
    "accidentalFlat" ACCIDENTAL_FLAT = 0xE260;
    "accidentalDoubleSharp" ACCIDENTAL_DOUBLE_SHARP = 0xE263;
    "accidentalDoubleFlat" ACCIDENTAL_DOUBLE_FLAT = 0xE264;
    "accidentalNaturalFlat" ACCIDENTAL_NATURAL_FLAT = 0xE267;
    "accidentalNaturalSharp" ACCIDENTAL_NATURAL_SHARP = 0xE268;
    "accidentalParensLeft" ACCIDENTAL_PARENS_LEFT = 0xE26A;
    "accidentalParensRight" ACCIDENTAL_PARENS_RIGHT = 0xE26B;

    // Clefs; the Change glyphs are the smaller clefs for a change inside a line.
    "gClef" G_CLEF = 0xE050;
    "fClef" F_CLEF = 0xE062;
    "cClef" C_CLEF = 0xE05C;
    "gClef8vb" G_CLEF_8VB = 0xE052;
    "fClef8vb" F_CLEF_8VB = 0xE064;
    "gClef8va" G_CLEF_8VA = 0xE053;
    "fClef8va" F_CLEF_8VA = 0xE065;
    "unpitchedPercussionClef1" UNPITCHED_PERCUSSION_CLEF_1 = 0xE069;
    "gClefChange" G_CLEF_CHANGE = 0xE07A;
    "fClefChange" F_CLEF_CHANGE = 0xE07C;
    "cClefChange" C_CLEF_CHANGE = 0xE07B;

    // Time signatures.
    "timeSig0" TIME_SIG_0 = 0xE080;
    "timeSig1" TIME_SIG_1 = 0xE081;
    "timeSig2" TIME_SIG_2 = 0xE082;
    "timeSig3" TIME_SIG_3 = 0xE083;
    "timeSig4" TIME_SIG_4 = 0xE084;
    "timeSig5" TIME_SIG_5 = 0xE085;
    "timeSig6" TIME_SIG_6 = 0xE086;
    "timeSig7" TIME_SIG_7 = 0xE087;
    "timeSig8" TIME_SIG_8 = 0xE088;
    "timeSig9" TIME_SIG_9 = 0xE089;
    "timeSigCommon" TIME_SIG_COMMON = 0xE08A;
    "timeSigCutCommon" TIME_SIG_CUT_COMMON = 0xE08B;

    // Dots.
    "augmentationDot" AUGMENTATION_DOT = 0xE1E7;

    // Articulations.
    "articStaccatoAbove" ARTIC_STACCATO_ABOVE = 0xE4A2;
    "articStaccatoBelow" ARTIC_STACCATO_BELOW = 0xE4A3;
    "articStaccatissimoAbove" ARTIC_STACCATISSIMO_ABOVE = 0xE4A6;
    "articStaccatissimoBelow" ARTIC_STACCATISSIMO_BELOW = 0xE4A7;
    "articTenutoAbove" ARTIC_TENUTO_ABOVE = 0xE4A4;
    "articTenutoBelow" ARTIC_TENUTO_BELOW = 0xE4A5;
    "articAccentAbove" ARTIC_ACCENT_ABOVE = 0xE4A0;
    "articAccentBelow" ARTIC_ACCENT_BELOW = 0xE4A1;
    "articMarcatoAbove" ARTIC_MARCATO_ABOVE = 0xE4AC;
    "articMarcatoBelow" ARTIC_MARCATO_BELOW = 0xE4AD;
    "articTenutoStaccatoAbove" ARTIC_TENUTO_STACCATO_ABOVE = 0xE4B2;
    "articTenutoStaccatoBelow" ARTIC_TENUTO_STACCATO_BELOW = 0xE4B3;
    // `-!` as a wedge; `\espressivo`, LilyPond's small "<>", is SMuFL's soft accent.
    "articStaccatissimoWedgeAbove" ARTIC_STACCATISSIMO_WEDGE_ABOVE = 0xE4A8;
    "articStaccatissimoWedgeBelow" ARTIC_STACCATISSIMO_WEDGE_BELOW = 0xE4A9;
    "articSoftAccentAbove" ARTIC_SOFT_ACCENT_ABOVE = 0xED40;
    "articSoftAccentBelow" ARTIC_SOFT_ACCENT_BELOW = 0xED41;

    // Fermatas: the plain one, then the very short and the two of Henze (`\veryshortfermata`,
    // `\henzeshortfermata`, `\henzelongfermata`).
    "fermataAbove" FERMATA_ABOVE = 0xE4C0;
    "fermataBelow" FERMATA_BELOW = 0xE4C1;
    "fermataVeryShortAbove" FERMATA_VERY_SHORT_ABOVE = 0xE4C2;
    "fermataVeryShortBelow" FERMATA_VERY_SHORT_BELOW = 0xE4C3;
    "fermataLongHenzeAbove" FERMATA_LONG_HENZE_ABOVE = 0xE4CA;
    "fermataLongHenzeBelow" FERMATA_LONG_HENZE_BELOW = 0xE4CB;
    "fermataShortHenzeAbove" FERMATA_SHORT_HENZE_ABOVE = 0xE4CC;
    "fermataShortHenzeBelow" FERMATA_SHORT_HENZE_BELOW = 0xE4CD;
    // `\shortfermata`, `\longfermata`, `\verylongfermata`.
    "fermataShortAbove" FERMATA_SHORT_ABOVE = 0xE4C4;
    "fermataShortBelow" FERMATA_SHORT_BELOW = 0xE4C5;
    "fermataLongAbove" FERMATA_LONG_ABOVE = 0xE4C6;
    "fermataLongBelow" FERMATA_LONG_BELOW = 0xE4C7;
    "fermataVeryLongAbove" FERMATA_VERY_LONG_ABOVE = 0xE4C8;
    "fermataVeryLongBelow" FERMATA_VERY_LONG_BELOW = 0xE4C9;

    // Dynamics: single letters, then the combined glyphs.
    "dynamicPiano" DYNAMIC_PIANO = 0xE520;
    "dynamicMezzo" DYNAMIC_MEZZO = 0xE521;
    "dynamicForte" DYNAMIC_FORTE = 0xE522;
    "dynamicRinforzando" DYNAMIC_RINFORZANDO = 0xE523;
    "dynamicSforzando" DYNAMIC_SFORZANDO = 0xE524;
    "dynamicZ" DYNAMIC_Z = 0xE525;
    "dynamicNiente" DYNAMIC_NIENTE = 0xE526;
    "dynamicPPPPPP" DYNAMIC_PPPPPP = 0xE527;
    "dynamicPPPPP" DYNAMIC_PPPPP = 0xE528;
    "dynamicPPPP" DYNAMIC_PPPP = 0xE529;
    "dynamicPPP" DYNAMIC_PPP = 0xE52A;
    "dynamicPP" DYNAMIC_PP = 0xE52B;
    "dynamicMP" DYNAMIC_MP = 0xE52C;
    "dynamicMF" DYNAMIC_MF = 0xE52D;
    "dynamicPF" DYNAMIC_PF = 0xE52E;
    "dynamicFF" DYNAMIC_FF = 0xE52F;
    "dynamicFFF" DYNAMIC_FFF = 0xE530;
    "dynamicFFFF" DYNAMIC_FFFF = 0xE531;
    "dynamicFFFFF" DYNAMIC_FFFFF = 0xE532;
    "dynamicFFFFFF" DYNAMIC_FFFFFF = 0xE533;
    "dynamicFortePiano" DYNAMIC_FORTE_PIANO = 0xE534;
    "dynamicForzando" DYNAMIC_FORZANDO = 0xE535;
    "dynamicRinforzando1" DYNAMIC_RINFORZANDO_1 = 0xE53C;
    "dynamicRinforzando2" DYNAMIC_RINFORZANDO_2 = 0xE53D;
    "dynamicSforzando1" DYNAMIC_SFORZANDO_1 = 0xE536;
    "dynamicSforzandoPiano" DYNAMIC_SFORZANDO_PIANO = 0xE537;
    "dynamicSforzandoPianissimo" DYNAMIC_SFORZANDO_PIANISSIMO = 0xE538;
    "dynamicSforzato" DYNAMIC_SFORZATO = 0xE539;
    "dynamicSforzatoPiano" DYNAMIC_SFORZATO_PIANO = 0xE53A;
    "dynamicSforzatoFF" DYNAMIC_SFORZATO_FF = 0xE53B;

    // Ornaments: trill, mordent (with line), prall (short trill, \prall), turns.
    "ornamentTrill" ORNAMENT_TRILL = 0xE566;
    "ornamentMordent" ORNAMENT_MORDENT = 0xE56D;
    "ornamentShortTrill" ORNAMENT_SHORT_TRILL = 0xE56C;
    "ornamentTurn" ORNAMENT_TURN = 0xE567;
    "ornamentTurnInverted" ORNAMENT_TURN_INVERTED = 0xE568;
    // LilyPond's other ornaments, each by the SMuFL glyph of its picture: `\prallprall`
    // (tremblement), `\haydnturn`, `\slashturn`, then the precomposed trills and mordents
    // `\lineprall`, `\upprall`, `\upmordent`, `\prallup`, `\prallmordent`, `\downprall`,
    // `\downmordent`, `\pralldown` (SMuFL names them after the Baroque ornaments they draw).
    "ornamentTremblement" ORNAMENT_TREMBLEMENT = 0xE56E;
    "ornamentHaydn" ORNAMENT_HAYDN = 0xE56F;
    "ornamentTurnSlash" ORNAMENT_TURN_SLASH = 0xE569;
    "ornamentPrecompAppoggTrill" ORNAMENT_PRECOMP_APPOGG_TRILL = 0xE5B2;
    "ornamentPrecompSlideTrillDAnglebert" ORNAMENT_PRECOMP_SLIDE_TRILL_DANGLEBERT = 0xE5B5;
    "ornamentPrecompSlideTrillBach" ORNAMENT_PRECOMP_SLIDE_TRILL_BACH = 0xE5B8;
    "ornamentPrecompTrillSuffixDandrieu" ORNAMENT_PRECOMP_TRILL_SUFFIX_DANDRIEU = 0xE5BB;
    "ornamentPrecompTrillWithMordent" ORNAMENT_PRECOMP_TRILL_WITH_MORDENT = 0xE5BD;
    "ornamentPrecompMordentUpperPrefix" ORNAMENT_PRECOMP_MORDENT_UPPER_PREFIX = 0xE5C6;
    "ornamentPrecompInvertedMordentUpperPrefix" ORNAMENT_PRECOMP_INVERTED_MORDENT_UPPER_PREFIX = 0xE5C7;
    "ornamentPrecompTrillLowerSuffix" ORNAMENT_PRECOMP_TRILL_LOWER_SUFFIX = 0xE5C8;

    // Brass mutes: `\stopped`, `\open`, `\halfopen`.
    "brassMuteClosed" BRASS_MUTE_CLOSED = 0xE5E5;
    "brassMuteHalfClosed" BRASS_MUTE_HALF_CLOSED = 0xE5E6;
    "brassMuteOpen" BRASS_MUTE_OPEN = 0xE5E7;

    // Strings: `\downbow`, `\upbow`, `\flageolet`, `\thumb`, `\snappizzicato`.
    "stringsDownBow" STRINGS_DOWN_BOW = 0xE610;
    "stringsUpBow" STRINGS_UP_BOW = 0xE612;
    "stringsHarmonic" STRINGS_HARMONIC = 0xE614;
    "stringsThumbPosition" STRINGS_THUMB_POSITION = 0xE624;
    "pluckedSnapPizzicatoBelow" PLUCKED_SNAP_PIZZICATO_BELOW = 0xE630;
    "pluckedSnapPizzicatoAbove" PLUCKED_SNAP_PIZZICATO_ABOVE = 0xE631;

    // Tremolo strokes on stems.
    "tremolo1" TREMOLO_1 = 0xE220;
    "tremolo2" TREMOLO_2 = 0xE221;
    "tremolo3" TREMOLO_3 = 0xE222;
    "tremolo4" TREMOLO_4 = 0xE223;
    "tremolo5" TREMOLO_5 = 0xE224;

    // Piano pedal marks.
    "keyboardPedalPed" KEYBOARD_PEDAL_PED = 0xE650;
    "keyboardPedalUp" KEYBOARD_PEDAL_UP = 0xE655;

    // Groups: brace is one glyph scaled to the group height; the bracket ends are two serifs.
    "brace" BRACE = 0xE000;
    "bracketTop" BRACKET_TOP = 0xE003;
    "bracketBottom" BRACKET_BOTTOM = 0xE004;

    // Repeats and navigation.
    "repeatDots" REPEAT_DOTS = 0xE043;
    "repeatDot" REPEAT_DOT = 0xE044;
    "segno" SEGNO = 0xE047;
    "coda" CODA = 0xE048;
    "codaSquare" CODA_SQUARE = 0xE049;

    // Tuplet numerals.
    "tuplet0" TUPLET_0 = 0xE880;
    "tuplet1" TUPLET_1 = 0xE881;
    "tuplet2" TUPLET_2 = 0xE882;
    "tuplet3" TUPLET_3 = 0xE883;
    "tuplet4" TUPLET_4 = 0xE884;
    "tuplet5" TUPLET_5 = 0xE885;
    "tuplet6" TUPLET_6 = 0xE886;
    "tuplet7" TUPLET_7 = 0xE887;
    "tuplet8" TUPLET_8 = 0xE888;
    "tuplet9" TUPLET_9 = 0xE889;
    "tupletColon" TUPLET_COLON = 0xE88A;

    // Grace notes, arpeggio, breath and caesura.
    "graceNoteSlashStemUp" GRACE_NOTE_SLASH_STEM_UP = 0xE564;
    "graceNoteSlashStemDown" GRACE_NOTE_SLASH_STEM_DOWN = 0xE565;
    "arpeggiato" ARPEGGIATO = 0xE63C;
    "arpeggiatoUp" ARPEGGIATO_UP = 0xE634;
    "arpeggiatoDown" ARPEGGIATO_DOWN = 0xE635;
    "breathMarkComma" BREATH_MARK_COMMA = 0xE4CE;
    "breathMarkTick" BREATH_MARK_TICK = 0xE4CF;
    "caesura" CAESURA = 0xE4D1;
    // One segment of a wavy line, repeated every `repeatOffset` and turned upright for an
    // arpeggio (SMuFL "Multi-segment lines").
    "wiggleArpeggiatoUp" WIGGLE_ARPEGGIATO_UP = 0xEAA9;
}

/// Code point of a glyph by its SMuFL name (`"noteheadBlack"`), if the engraver knows it.
pub fn code_of(name: &str) -> Option<u32> {
    GLYPHS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// SMuFL name of a code point, if the engraver knows it.
pub fn name_of(code: u32) -> Option<&'static str> {
    GLYPHS.iter().find(|(_, c)| *c == code).map(|(n, _)| *n)
}

/// Time signature digit glyph for 0..=9 (the ten digits are consecutive in SMuFL).
pub fn time_sig_digit(d: u32) -> Option<u32> {
    (d <= 9).then_some(TIME_SIG_0 + d)
}

/// Tuplet numeral glyph for 0..=9 (consecutive in SMuFL).
pub fn tuplet_digit(d: u32) -> Option<u32> {
    (d <= 9).then_some(TUPLET_0 + d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_and_codes_are_unique_and_private_use() {
        let mut names = HashSet::new();
        let mut codes = HashSet::new();
        for (n, c) in GLYPHS {
            assert!(names.insert(*n), "duplicate name {n}");
            assert!(codes.insert(*c), "duplicate code U+{c:04X} ({n})");
            // SMuFL lives in the Private Use Area U+E000..U+F8FF.
            assert!(
                (0xE000..=0xF8FF).contains(c),
                "{n}: U+{c:04X} outside the PUA"
            );
        }
        assert!(GLYPHS.len() > 100);
    }

    #[test]
    fn lookups_and_digits() {
        assert_eq!(code_of("noteheadBlack"), Some(NOTEHEAD_BLACK));
        assert_eq!(name_of(0xE0A4), Some("noteheadBlack"));
        assert_eq!(code_of("noSuchGlyph"), None);
        assert_eq!(time_sig_digit(4), Some(TIME_SIG_4));
        assert_eq!(time_sig_digit(9), Some(TIME_SIG_9));
        assert_eq!(time_sig_digit(10), None);
        assert_eq!(tuplet_digit(3), Some(TUPLET_3));
        assert_eq!(name_of(tuplet_digit(7).unwrap()), Some("tuplet7"));
        // Spot checks against SMuFL's published table.
        assert_eq!(G_CLEF, 0xE050);
        assert_eq!(REST_QUARTER, 0xE4E5);
        assert_eq!(FLAG_8TH_UP, 0xE240);
        assert_eq!(ACCIDENTAL_SHARP, 0xE262);
        assert_eq!(DYNAMIC_FORTE, 0xE522);
    }
}
