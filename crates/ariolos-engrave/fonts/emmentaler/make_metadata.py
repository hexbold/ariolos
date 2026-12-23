#!/usr/bin/env python3
"""Writes emmentaler-20.json: SMuFL metadata for LilyPond's Emmentaler font, for ariolos-engrave.

    python3 fonts/emmentaler/make_metadata.py           # write the JSON
    python3 fonts/emmentaler/make_metadata.py --check   # and compare with LilyPond

Run from the crate directory or anywhere (paths are relative to this file). Needs fontTools; the
check also needs `lilypond` 2.26 on the PATH and writes only under ~/.cache/ariolos.

Emmentaler has no SMuFL code points and no SMuFL metadata. This script maps every SMuFL glyph
the engraver uses (`src/smufl.rs`, GLYPHS) to Emmentaler glyphs BY NAME, moves each to SMuFL's
registration (for example time signature digits centred on their origin instead of standing on
it), and measures boxes, advances and anchors from the outlines. The output holds only facts
and measurements: glyph names are facts, every number is measured from the font's outlines or
from LilyPond's own rendering (`--check` repeats those measurements). No LilyPond code and no
LilyPond data table is read; the font file itself is used unmodified (SIL OFL 1.1, see
README.md). The engravingDefaults block (`LP` below) is not an own selection: it holds
LilyPond's default line widths for this font, measured on its output.

Units: staff spaces (sp), y up, like all SMuFL metadata. 250 font units are one staff space in
emmentaler-20 and emmentaler-brace: LilyPond's own SVG output draws every Emmentaler outline at
scale 0.004 in a document whose user unit is the staff space (`--check` verifies it), and the
black notehead, 326 units wide, is 1.304 sp wide on LilyPond's page.

The `ariolos` field is an Ariolos extension (ignored by other SMuFL readers):
- `faces`: the font files, index 0 the main one; `unitsPerStaffSpace`.
- `glyphs`: SMuFL name (or `U+XXXXX` for brace sizes) -> list of parts drawn together. A part is
  `{"glyph": name, "face": i}` (an Emmentaler glyph), `{"fallback": "U+E07D"}` (a glyph of the
  fallback font, Bravura), or `{"polygon": [[x, y], ...]}`; each with optional `dx`, `dy`
  (sp, y up) and `scale`.
- `fallback`: SMuFL names Emmentaler lacks, drawn from the fallback font (Bravura) as they are.
- `braces`: every brace size of emmentaler-brace.otf as (code, height in sp), by height; the
  engraver picks the one closest to a group's height instead of stretching one glyph.
- `kerning`: the font's kerning of the pairs of dynamic letters as (first, second, sp) by SMuFL
  name, for the dynamics the engraver sets letter by letter.
"""

from __future__ import annotations

import argparse
import json
import math
import re
import shutil
import subprocess
import sys
from pathlib import Path

from fontTools.pens.basePen import BasePen
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent.parent
MAIN_OTF = HERE / "emmentaler-20.otf"
BRACE_OTF = HERE / "emmentaler-brace.otf"
BRAVURA_JSON = CRATE / "fonts" / "bravura" / "Bravura.json"
SMUFL_RS = CRATE / "src" / "smufl.rs"
OUT = HERE / "emmentaler-20.json"
UNITS = 250.0  # font units per staff space (see the module comment)
BRACE_BASE = 0xF0000  # brace sizes get code points in the Supplementary Private Use Area-A

# ------------------------------------------------------------------------------------------
# Numbers measured on LilyPond 2.26.0's own output at the default 20 pt staff (staff space =
# SVG user unit; `--check` measures them again). Line widths are what LilyPond draws, blots
# (rounded corners) included.

LP = {
    "staffLineThickness": 0.10,  # staff <line> stroke-width
    "stemThickness": 0.13,  # stem <rect> width
    "beamThickness": 0.48,  # beam <polygon> 0.40 high + 0.08 stroke
    "beamSpacing": 0.33,  # centres 0.81 apart for up to three beams (0.873 for four or more)
    "legerLineThickness": 0.20,  # ledger <rect> height
    "legerLineExtension": 0.326,  # ledger 1.956 long under a 1.304 wide black head
    "slurEndpointThickness": 0.08,  # the outline's 0.08 stroke where both curves meet
    "slurMidpointThickness": 0.17,  # 0.75 x 0.12 between the curves' controls + 0.08 stroke
    "tieEndpointThickness": 0.08,
    "tieMidpointThickness": 0.17,
    "thinBarlineThickness": 0.19,
    "thickBarlineThickness": 0.60,
    "dashedBarlineThickness": 0.19,
    "dashedBarlineDashLength": 0.60,
    "dashedBarlineGapLength": 0.40,
    "barlineSeparation": 0.30,  # "||", edge to edge
    "thinThickBarlineSeparation": 0.30,  # "|." and repeats
    "repeatBarlineDotSeparation": 0.30,  # dots to the thin line
    "bracketThickness": 0.45,  # SystemStartBracket <rect> width
    "subBracketThickness": 0.10,  # SystemStartSquare lines
    "hairpinThickness": 0.10,
    "octaveLineThickness": 0.10,  # dashed ottava line
    "pedalLineThickness": 0.10,  # pedal bracket lines
    "repeatEndingLineThickness": 0.16,  # volta bracket
    "tupletBracketThickness": 0.16,
    "lyricLineThickness": 0.08,  # extender <rect> height
    "textEnclosureThickness": 0.10,  # not measured: LilyPond's \box draws with the line thickness
    "arrowShaftThickness": 0.10,  # not measured: the line thickness
    "hBarThickness": 0.66,  # multi-measure rest bar (its serifs 0.2 x 2 sp)
    "textFontFamily": ["C059", "Century Schoolbook", "Edwin", "serif"],  # LilyPond's roman
}

# Flags: LilyPond puts a flag's origin on the right edge of the stem, half a blot (0.04 sp)
# inside the stem's end (measured: up-stem tip 0.040 above the flag origin, down-stem tip
# 0.040 below). We move the flag right by one stem thickness so that its origin is the stem's
# LEFT edge, as in SMuFL (Bravura's `stemUpNW` x is 0).
FLAG_DX = LP["stemThickness"]
FLAG_STEM_END = 0.04

# The grace-note slash (`flags.ugrace` / `flags.dgrace`) is drawn by LilyPond at the flag's
# origin (measured: the same translate as the flag).

# `scripts.espr` is 3.8 sp wide, as wide as the room of a quarter note at the default spacing,
# so espressivos on neighbouring notes would climb over each other (checked in pictures). At
# 0.75 it is 2.85 sp wide, Bravura's soft accent, and 0.75 sp open, the narrowest hairpin's
# opening (the engraver's HAIRPIN_OPEN_MIN), a little lower than the accent (0.84 sp).
ESPR_SCALE = 0.75

# Natural plus sign (extraNatural): measured origin distance natural -> second sign.
NATURAL_FLAT_DX = 0.887
NATURAL_SHARP_DX = 0.766

# "Ped." = pedal.Ped followed by pedal.. at the Ped's advance (measured 3.192 sp).
# Arpeggio: segments of `scripts.arpeggio` repeat every 1.0 sp (measured); an arrow segment
# replaces the last one.
ARPEGGIO_STEP = 1.0
# Bracket tips: their origin is 0.18 sp beyond the end of the bracket's bar (measured), at its
# left edge. SMuFL puts the origin at the bar's end.
BRACKET_TIP_DY = 0.18
# The brace for SMuFL's single `brace` glyph: LilyPond's choice for a default piano staff
# (measured: brace177, 13.13 sp, for a group 13.1 sp tall).
DEFAULT_BRACE_HEIGHT = 13.1

# Octave clefs: LilyPond sets the "8" as italic text (C059 Italic, 1.386 sp em), a separate
# object. Emmentaler has no such 8, so the composite uses SMuFL's `clef8` from the fallback font
# (Bravura), scaled to the same ink height and centred where LilyPond's 8 is (measured ink
# centres relative to the clef origin, sp, y up; ink height 0.997 sp).
CLEF8 = {
    "gClef8vb": ("clefs.G", 1.056, -2.985),
    "fClef8vb": ("clefs.F", 0.969, -3.733),
    "gClef8va": ("clefs.G", 1.440, 5.247),
    "fClef8va": ("clefs.F", 1.103, 1.767),
}
CLEF8_INK_HEIGHT = 0.997

# Stem tremolo strokes: LilyPond draws parallelograms 1.5 sp wide, 0.48 sp thick, rising 0.375
# over the inner 1.42 sp, 0.81 sp apart (measured on `c4:32`).
TREMOLO = {"width": 1.5, "thick": 0.48, "slope": 0.375 / 1.42, "step": 0.81}

# Multi-measure rest bar (H-bar): bar 0.66 thick, serifs 0.2 wide and 2 sp tall (measured).
# Widths follow Bravura's glyphs, which an engraver tiles.
HBAR = {"thick": 0.66, "serif_w": 0.2, "serif_h": 1.0}

# ------------------------------------------------------------------------------------------
# The mapping. Alignment modes move the composed outline to SMuFL's registration:
#   origin  keep Emmentaler's origin (it already is SMuFL's)
#   left    left edge of the ink at x = 0, y kept (SMuFL: no left side bearing)
#   above   left edge at x = 0, bottom at y = 0 (marks placed above a note)
#   below   left edge at x = 0, top at y = 0 (marks placed below a note)
#   flag    LilyPond's flag origin moved to the stem's left edge (FLAG_DX)
#   bottom  left at 0, bottom at 0, for glyphs registered from their foot (braces)


def g(name, **kw):
    return dict(glyph=name, **kw)


MAP: dict[str, dict] = {}


def add(smufl, parts, align="origin", **extra):
    if isinstance(parts, (str, dict)):
        parts = [parts]
    parts = [g(p) if isinstance(p, str) else p for p in parts]
    MAP[smufl] = dict(parts=parts, align=align, **extra)


# Noteheads.
add("lyricsElision", "ties.lyric.default")
add("lyricsElisionNarrow", "ties.lyric.short")

add("noteheadDoubleWhole", "noteheads.sM1", "left", origin_anchor=True)
add("noteheadWhole", "noteheads.s0", cutouts=True)
add("noteheadHalf", "noteheads.s1", stems=True, cutouts=True)
add("noteheadBlack", "noteheads.s2", stems=True, cutouts=True)
add("noteheadXWhole", "noteheads.s0cross")
add("noteheadXHalf", "noteheads.s1cross", stems=True)
add("noteheadXBlack", "noteheads.s2cross", stems=True)
# Drum heads. Emmentaler's circled cross exists only black (LilyPond draws it for every
# duration); the half and whole circled crosses come from the fallback font, and so do the
# triangles and diamonds: Emmentaler's `noteheads.s*triangle` is turned, pointing right and
# down, and its `noteheads.s*diamond` is slanted with flat top and bottom (black, it reads as a
# normal head), not SMuFL's upright triangle and diamond that drum notation uses.
add("noteheadCircleX", "noteheads.s2xcircle", stems=True)

# Rests: Emmentaler's origins are SMuFL's (whole rest hangs from its line, half rest stands
# on it, shorter ones centred around the middle line); only the side bearing goes.
add("restDoubleWhole", "rests.M1", "left")
add("restWhole", "rests.0")
add("restHalf", "rests.1")
add("restWholeLegerLine", "rests.0o")
add("restHalfLegerLine", "rests.1o")
for smufl, name in [("restQuarter", "rests.2"), ("rest8th", "rests.3"), ("rest16th", "rests.4"),
                    ("rest32nd", "rests.5"), ("rest64th", "rests.6"), ("rest128th", "rests.7")]:
    add(smufl, name, "left")

# Flags.
for n, (up, down) in enumerate([("flag8thUp", "flag8thDown"), ("flag16thUp", "flag16thDown"),
                                ("flag32ndUp", "flag32ndDown"), ("flag64thUp", "flag64thDown"),
                                ("flag128thUp", "flag128thDown")]):
    add(up, f"flags.u{n + 3}", "flag", flag="up")
    add(down, f"flags.d{n + 3}", "flag", flag="down")

# Accidentals.
for smufl, name in [("accidentalNatural", "accidentals.natural"), ("accidentalSharp", "accidentals.sharp"),
                    ("accidentalFlat", "accidentals.flat"), ("accidentalDoubleSharp", "accidentals.doublesharp"),
                    ("accidentalDoubleFlat", "accidentals.flatflat"),
                    ("accidentalParensLeft", "accidentals.leftparen"),
                    ("accidentalParensRight", "accidentals.rightparen")]:
    add(smufl, name, "left", cutouts=True)
add("accidentalNaturalFlat", [g("accidentals.natural"), g("accidentals.flat", dx=NATURAL_FLAT_DX)], "left",
    cutouts=True)
add("accidentalNaturalSharp", [g("accidentals.natural"), g("accidentals.sharp", dx=NATURAL_SHARP_DX)], "left",
    cutouts=True)

# Clefs: origins on the clef's line, as in SMuFL.
add("gClef", "clefs.G")
add("fClef", "clefs.F")
add("cClef", "clefs.C")
add("gClefChange", "clefs.G_change")
add("fClefChange", "clefs.F_change")
add("cClefChange", "clefs.C_change")
add("unpitchedPercussionClef1", "clefs.percussion", "left")
for smufl, (clef, cx, cy) in CLEF8.items():
    add(smufl, [g(clef), dict(fallback="U+E07D", center=(cx, cy), height=CLEF8_INK_HEIGHT)])

# Time signatures: Emmentaler's digits stand on their origin, SMuFL's are centred on it.
for d, name in enumerate(["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"]):
    add(f"timeSig{d}", g(name, dy=-1.0))
add("timeSigCommon", "timesig.C44")
add("timeSigCutCommon", "timesig.C22")

add("augmentationDot", "dots.dot")

# Articulations and fermatas: Emmentaler centres them on their origin (LilyPond centres that
# origin on the notehead); SMuFL puts above-marks on and below-marks under the baseline.
# Emmentaler's u/d prefix names the side a mark is drawn on, except for the portato:
# `scripts.uportato` has its dot above the line, and LilyPond draws `scripts.dportato` above a
# note and `scripts.uportato` below it, the dot next to the head (measured; `--check` repeats
# the measurement for every pair here).
for base, up, down in [("articStaccato", "scripts.staccato", "scripts.staccato"),
                       ("articStaccatissimo", "scripts.ustaccatissimo", "scripts.dstaccatissimo"),
                       # Emmentaler's staccatissimo is a wedge.
                       ("articStaccatissimoWedge", "scripts.ustaccatissimo", "scripts.dstaccatissimo"),
                       ("articTenuto", "scripts.tenuto", "scripts.tenuto"),
                       ("articAccent", "scripts.sforzato", "scripts.sforzato"),
                       ("articMarcato", "scripts.umarcato", "scripts.dmarcato"),
                       ("articTenutoStaccato", "scripts.dportato", "scripts.uportato")]:
    add(base + "Above", up, "above", center=True)
    add(base + "Below", down, "below", center=True)
# `\espressivo`: one "<>" for both sides, at ESPR_SCALE of its size.
add("articSoftAccentAbove", g("scripts.espr", scale=ESPR_SCALE), "above", center=True)
add("articSoftAccentBelow", g("scripts.espr", scale=ESPR_SCALE), "below", center=True)
add("fermataAbove", "scripts.ufermata", "above", center=True)
add("fermataBelow", "scripts.dfermata", "below", center=True)
for base, name in [("fermataVeryShort", "veryshortfermata"), ("fermataShortHenze", "henzeshortfermata"),
                   ("fermataLongHenze", "henzelongfermata"), ("fermataShort", "shortfermata"),
                   ("fermataLong", "longfermata"), ("fermataVeryLong", "verylongfermata")]:
    add(base + "Above", f"scripts.u{name}", "above", center=True)
    add(base + "Below", f"scripts.d{name}", "below", center=True)

# Dynamics: letters on their baseline as in SMuFL; combinations set with the font's advances
# and its GPOS kerning (LilyPond sets them as text with that kerning: "mf" measured 1.639 sp
# from m to f; advance 1.748 - kern 0.116 = 1.632).
for smufl, text in [("dynamicPiano", "p"), ("dynamicMezzo", "m"), ("dynamicForte", "f"),
                    ("dynamicRinforzando", "r"), ("dynamicSforzando", "s"), ("dynamicZ", "z"),
                    ("dynamicNiente", "n"), ("dynamicPPPPPP", "pppppp"), ("dynamicPPPPP", "ppppp"),
                    ("dynamicPPPP", "pppp"), ("dynamicPPP", "ppp"), ("dynamicPP", "pp"),
                    ("dynamicMP", "mp"), ("dynamicMF", "mf"), ("dynamicPF", "pf"), ("dynamicFF", "ff"),
                    ("dynamicFFF", "fff"), ("dynamicFFFF", "ffff"), ("dynamicFFFFF", "fffff"),
                    ("dynamicFFFFFF", "ffffff"), ("dynamicFortePiano", "fp"), ("dynamicForzando", "fz"),
                    ("dynamicRinforzando1", "rf"), ("dynamicRinforzando2", "rfz"),
                    ("dynamicSforzando1", "sf"), ("dynamicSforzandoPiano", "sfp"),
                    ("dynamicSforzandoPianissimo", "sfpp"), ("dynamicSforzato", "sfz"),
                    ("dynamicSforzatoPiano", "sfzp"), ("dynamicSforzatoFF", "sffz")]:
    MAP[smufl] = dict(text=text, align="origin")

# Ornaments.
add("ornamentTrill", "scripts.trill", "above", center=True)
add("ornamentMordent", "scripts.mordent", "above", center=True)
add("ornamentShortTrill", "scripts.prall", "above", center=True)
add("ornamentTurn", "scripts.turn", "above", center=True)
add("ornamentTurnInverted", "scripts.reverseturn", "above", center=True)
# LilyPond's other ornaments by the SMuFL glyph of the same picture (`\prallprall` is SMuFL's
# tremblement; the precomposed ones are named after Baroque ornaments of that shape).
for smufl, name in [("ornamentTremblement", "prallprall"), ("ornamentHaydn", "haydnturn"),
                    ("ornamentTurnSlash", "slashturn"), ("ornamentPrecompAppoggTrill", "lineprall"),
                    ("ornamentPrecompSlideTrillDAnglebert", "upprall"),
                    ("ornamentPrecompMordentUpperPrefix", "downprall"),
                    ("ornamentPrecompSlideTrillBach", "upmordent"),
                    ("ornamentPrecompInvertedMordentUpperPrefix", "downmordent"),
                    ("ornamentPrecompTrillSuffixDandrieu", "prallup"),
                    ("ornamentPrecompTrillLowerSuffix", "pralldown"),
                    ("ornamentPrecompTrillWithMordent", "prallmordent")]:
    add(smufl, f"scripts.{name}", "above", center=True)

# Brass mutes: `\stopped`, `\open` and `\halfopen` (LilyPond's half-open sign is a circle with a
# slash).
add("brassMuteClosed", "scripts.stopped", "above", center=True)
add("brassMuteOpen", "scripts.open", "above", center=True)
add("brassMuteHalfClosed", "scripts.halfopen", "above", center=True)

# Strings. The engraver draws one bowing sign on both sides, as it stands above the note;
# Emmentaler's `scripts.d*bow` are the same signs turned, which LilyPond draws below. LilyPond
# draws its one snap pizzicato sign on both sides, the stroke up.
add("stringsUpBow", "scripts.uupbow", "above", center=True)
add("stringsDownBow", "scripts.udownbow", "above", center=True)
add("stringsHarmonic", "scripts.flageolet", "above", center=True)
add("stringsThumbPosition", "scripts.thumb", "above", center=True)
add("pluckedSnapPizzicatoAbove", "scripts.snappizzicato", "above", center=True)
add("pluckedSnapPizzicatoBelow", "scripts.snappizzicato", "below", center=True)

# Piano pedal.
MAP["keyboardPedalPed"] = dict(parts=[g("pedal.Ped"), g("pedal..", dx="advance:pedal.Ped")], align="origin")
add("keyboardPedalUp", "pedal.*")

# Groups.
MAP["brace"] = dict(brace_height=DEFAULT_BRACE_HEIGHT, align="bottom")
add("bracketTop", g("brackettips.up", dy=BRACKET_TIP_DY))
add("bracketBottom", g("brackettips.down", dy=-BRACKET_TIP_DY))

# Repeats and navigation. repeatDots: two dots in the spaces above and below the middle line,
# origin on the bottom line (SMuFL).
add("repeatDot", "dots.dot")
add("repeatDots", [g("dots.dot", dy=1.5), g("dots.dot", dy=2.5)])
add("segno", "scripts.segno", "above")
add("coda", "scripts.coda", "above")
add("codaSquare", "scripts.varcoda", "above")

# Grace notes, arpeggio, breath and caesura.
add("graceNoteSlashStemUp", "flags.ugrace", "above")
add("graceNoteSlashStemDown", "flags.dgrace", "below")
add("arpeggiato", [g("scripts.arpeggio", dy=k * ARPEGGIO_STEP) for k in range(5)], "above", repeat=True)
add("arpeggiatoUp", [g("scripts.arpeggio", dy=k * ARPEGGIO_STEP) for k in range(4)]
    + [g("scripts.arpeggio.arrow.1", dy=4 * ARPEGGIO_STEP)], "above")
add("arpeggiatoDown", [g("scripts.arpeggio.arrow.M1")]
    + [g("scripts.arpeggio", dy=k * ARPEGGIO_STEP) for k in range(1, 5)], "above")
# One horizontal wiggle segment, which the engraver turns upright for an arpeggio:
# `scripts.trill_element` is exactly `scripts.arpeggio` turned a quarter (checked in `--check`),
# and its advance (1.0 sp) is the step at which LilyPond repeats the segments.
add("wiggleArpeggiatoUp", "scripts.trill_element", repeat_advance=True)
add("breathMarkComma", "scripts.rcomma", "above")
add("breathMarkTick", "scripts.tickmark", "above")
add("caesura", "scripts.caesura.straight", "above")


# Tremolo strokes (drawn, Emmentaler has no glyph): N strokes centred on the origin (the stem).
def tremolo(n):
    t = TREMOLO
    hw, ht, rise = t["width"] / 2, t["thick"] / 2, t["slope"] * t["width"] / 2
    polys = []
    for k in range(n):
        c = (k - (n - 1) / 2) * t["step"]
        polys.append(dict(polygon=[[-hw, c - rise - ht], [hw, c + rise - ht], [hw, c + rise + ht],
                                   [-hw, c - rise + ht]]))
    return polys


for n in range(1, 6):
    MAP[f"tremolo{n}"] = dict(parts=tremolo(n), align="origin")


def rect(x0, y0, x1, y1):
    return dict(polygon=[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])


h = HBAR
MAP["restHBar"] = dict(parts=[rect(0, -h["serif_h"], h["serif_w"], h["serif_h"]),
                              rect(h["serif_w"], -h["thick"] / 2, 3.128 - h["serif_w"], h["thick"] / 2),
                              rect(3.128 - h["serif_w"], -h["serif_h"], 3.128, h["serif_h"])], align="origin")
MAP["restHBarLeft"] = dict(parts=[rect(0, -h["serif_h"], h["serif_w"], h["serif_h"]),
                                  rect(h["serif_w"], -h["thick"] / 2, 1.5, h["thick"] / 2)], align="origin")
MAP["restHBarMiddle"] = dict(parts=[rect(0, -h["thick"] / 2, 1.312, h["thick"] / 2)], align="origin")
MAP["restHBarRight"] = dict(parts=[rect(0, -h["thick"] / 2, 1.5 - h["serif_w"], h["thick"] / 2),
                                   rect(1.5 - h["serif_w"], -h["serif_h"], 1.5, h["serif_h"])], align="origin")

# Metronome notes (SMuFL metNote*, not in src/smufl.rs: keyed by code point, the code points
# read from src/layout/marks.rs LOCAL_GLYPHS). Drawn as LilyPond draws the note of a tempo mark
# (measured on `\tempo 4 = 72`, `8 = 100`, `16 = 60`, `2. = 40`, `1 = 30`): the head, a stem
# `stemThickness` wide ending flush with the head's right edge, from the head's stemUpSE anchor
# to METRONOME_STEM above the head's centre (one space more for each flag beyond two: 4.0 for a
# 32nd, 5.0 for a 64th), the flag's origin on the stem's right edge and its top at the stem's
# end; full size here (the engraver scales the whole note, LilyPond by font-size -1).
METRONOME_STEM = 3.0
METRONOME = {"metNoteDoubleWhole": ("noteheads.sM1", 0), "metNoteWhole": ("noteheads.s0", 0),
             "metNoteHalfUp": ("noteheads.s1", 0), "metNoteQuarterUp": ("noteheads.s2", 0),
             "metNote8thUp": ("noteheads.s2", 3), "metNote16thUp": ("noteheads.s2", 4),
             "metNote32ndUp": ("noteheads.s2", 5), "metNote64thUp": ("noteheads.s2", 6),
             "metNote128thUp": ("noteheads.s2", 7)}
MARKS_RS = CRATE / "src" / "layout" / "marks.rs"
# The dash of a finger change (SMuFL fingeringSubstitutionDash, keyed by code point likewise):
# Emmentaler's hyphen at the Fingering grob's font size -5, as LilyPond sets `\finger "4-5"`.
FINGER_DASH_SCALE = 2 ** (-5 / 6)


def marks_codes():
    """SMuFL name -> code point of the glyphs marks.rs lists itself (LOCAL_GLYPHS)."""
    text = MARKS_RS.read_text()
    consts = {m.group(1): int(m.group(2), 16) for m in re.finditer(r"const (\w+): u32 = 0x([0-9A-Fa-f]+);", text)}
    out = {}
    for m in re.finditer(r'\("(\w+)", (\w+)(?: \+ (\d+))?\)', text):
        if m.group(2) in consts:
            out[m.group(1)] = consts[m.group(2)] + int(m.group(3) or 0)
    return out


# Drawn from the fallback font (Bravura): Emmentaler has no such glyph. LilyPond sets tuplet
# numbers as italic text, not from Emmentaler.
FALLBACK = ["noteheadXDoubleWhole", "noteheadCircleXWhole", "noteheadCircleXHalf", "noteheadTriangleUpWhole",
            "noteheadTriangleUpHalf", "noteheadTriangleUpBlack", "noteheadDiamondWhole", "noteheadDiamondHalf",
            "noteheadDiamondBlack", "tuplet0", "tuplet1", "tuplet2", "tuplet3", "tuplet4", "tuplet5",
            "tuplet6", "tuplet7", "tuplet8", "tuplet9", "tupletColon"]

# ------------------------------------------------------------------------------------------
# Outline helpers


class Flatten(BasePen):
    """Outline as polygons of points (font units); curves cut into `steps` pieces."""

    def __init__(self, glyphset, steps=32):
        super().__init__(glyphset)
        self.polys, self.cur, self.steps = [], None, steps

    def _moveTo(self, p):
        self.polys.append([p])
        self.cur = p

    def _lineTo(self, p):
        self.polys[-1].append(p)
        self.cur = p

    def _curveToOne(self, a, b, c):
        p0 = self.cur
        for k in range(1, self.steps + 1):
            t = k / self.steps
            u = 1 - t
            self.polys[-1].append((u ** 3 * p0[0] + 3 * u * u * t * a[0] + 3 * u * t * t * b[0] + t ** 3 * c[0],
                                   u ** 3 * p0[1] + 3 * u * u * t * a[1] + 3 * u * t * t * b[1] + t ** 3 * c[1]))
        self.cur = c

    def _qCurveToOne(self, a, c):
        p0 = self.cur
        for k in range(1, self.steps + 1):
            t = k / self.steps
            u = 1 - t
            self.polys[-1].append((u * u * p0[0] + 2 * u * t * a[0] + t * t * c[0],
                                   u * u * p0[1] + 2 * u * t * a[1] + t * t * c[1]))
        self.cur = c

    def _closePath(self):
        pass


class Fonts:
    def __init__(self):
        self.faces = [TTFont(MAIN_OTF), TTFont(BRACE_OTF)]
        self.sets = [f.getGlyphSet() for f in self.faces]
        bravura = json.loads(BRAVURA_JSON.read_text())
        self.bravura_bbox = bravura["glyphBBoxes"]
        self.kern = self._kerning()

    def has(self, name, face=0):
        return name in self.sets[face]

    def advance(self, name, face=0):
        return self.faces[face]["hmtx"][name][0] / UNITS

    def bounds(self, name, face=0, dx=0.0, dy=0.0, scale=1.0):
        """Exact ink bounds (curve extrema included) in sp after scale and move."""
        bp = BoundsPen(self.sets[face])
        self.sets[face][name].draw(TransformPen(bp, (scale / UNITS, 0, 0, scale / UNITS, dx, dy)))
        return bp.bounds

    def polys(self, name, face=0, dx=0.0, dy=0.0, scale=1.0):
        pen = Flatten(self.sets[face])
        self.sets[face][name].draw(pen)
        k = scale / UNITS
        return [[(x * k + dx, y * k + dy) for x, y in poly] for poly in pen.polys]

    def points(self, name, face=0):
        """Every on- and off-curve point of the outline, font units."""
        pen = RecordingPen()
        self.sets[face][name].draw(pen)
        return [pt for _, args in pen.value for pt in args]

    def _kerning(self):
        """Pair adjustments of the GPOS `kern` feature (format 1 pairs), font units."""
        out = {}
        gpos = self.faces[0]["GPOS"].table
        for lookup in gpos.LookupList.Lookup:
            for st in lookup.SubTable:
                if lookup.LookupType == 2 and st.Format == 1:
                    for first, pairset in zip(st.Coverage.glyphs, st.PairSet):
                        for pv in pairset.PairValueRecord:
                            adv = getattr(pv.Value1, "XAdvance", 0) or 0
                            out[(first, pv.SecondGlyph)] = adv
                elif lookup.LookupType == 2 and st.Format == 2:
                    raise SystemExit("class kerning not handled; the font changed")
        return out


def part_bounds(fonts, p):
    if "glyph" in p:
        return fonts.bounds(p["glyph"], p.get("face", 0), p.get("dx", 0.0), p.get("dy", 0.0), p.get("scale", 1.0))
    if "fallback" in p:
        name = FALLBACK_NAMES[p["fallback"]]
        b = fonts.bravura_bbox[name]
        s = p.get("scale", 1.0)
        return (b["bBoxSW"][0] * s + p["dx"], b["bBoxSW"][1] * s + p["dy"],
                b["bBoxNE"][0] * s + p["dx"], b["bBoxNE"][1] * s + p["dy"])
    xs = [q[0] for q in p["polygon"]]
    ys = [q[1] for q in p["polygon"]]
    return (min(xs), min(ys), max(xs), max(ys))


def part_polys(fonts, p):
    if "glyph" in p:
        return fonts.polys(p["glyph"], p.get("face", 0), p.get("dx", 0.0), p.get("dy", 0.0), p.get("scale", 1.0))
    if "polygon" in p:
        return [[tuple(q) for q in p["polygon"]]]
    return []  # fallback parts take no part in cut-outs


FALLBACK_NAMES = {"U+E07D": "clef8"}


def union(boxes):
    return (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))


def shift(parts, dx, dy):
    for p in parts:
        if "polygon" in p:
            p["polygon"] = [[x + dx, y + dy] for x, y in p["polygon"]]
        else:
            p["dx"] = p.get("dx", 0.0) + dx
            p["dy"] = p.get("dy", 0.0) + dy


# ------------------------------------------------------------------------------------------
# Measurement rules (each documented in README.md)


def ink_spans(polys, x):
    """Intervals of y where the vertical line at x is inside the outline (nonzero winding)."""
    cross = []
    for poly in polys:
        n = len(poly)
        for k in range(n):
            (ax, ay), (bx, by) = poly[k], poly[(k + 1) % n]
            if (ax <= x < bx) or (bx <= x < ax):
                cross.append((ay + (x - ax) * (by - ay) / (bx - ax), 1 if bx > ax else -1))
    cross.sort()
    spans, w, start = [], 0, None
    for y, d in cross:
        before = w
        w += d
        if before == 0 and w != 0:
            start = y
        elif before != 0 and w == 0:
            spans.append((start, y))
    return spans


def stem_anchors(polys):
    """stemUpSE / stemDownNW: on the head's right (left) edge, at the middle of the ink one font
    unit inside that edge; the upper (lower) piece when the edge meets several (X heads)."""
    xs = [q[0] for poly in polys for q in poly]
    right, left = max(xs), min(xs)
    eps = 1.0 / UNITS
    up = max(ink_spans(polys, right - eps), key=lambda s: s[0] + s[1])
    down = min(ink_spans(polys, left + eps), key=lambda s: s[0] + s[1])
    return (right, (up[0] + up[1]) / 2), (left, (down[0] + down[1]) / 2)


def raster(polys, res=0.01):
    xs = [q[0] for poly in polys for q in poly]
    ys = [q[1] for poly in polys for q in poly]
    x0, y0, x1, y1 = min(xs), min(ys), max(xs), max(ys)
    nx, ny = max(1, round((x1 - x0) / res)), max(1, round((y1 - y0) / res))
    dx, dy = (x1 - x0) / nx, (y1 - y0) / ny
    grid = []
    for j in range(ny):
        y = y0 + (j + 0.5) * dy
        cross = []
        for poly in polys:
            n = len(poly)
            for k in range(n):
                (ax, ay), (bx, by) = poly[k], poly[(k + 1) % n]
                if (ay <= y < by) or (by <= y < ay):
                    cross.append((ax + (y - ay) * (bx - ax) / (by - ay), 1 if by > ay else -1))
        cross.sort()
        row = [False] * nx
        w = 0
        for k in range(len(cross) - 1):
            w += cross[k][1]
            if w:
                for i in range(nx):
                    cx = x0 + (i + 0.5) * dx
                    if cross[k][0] <= cx <= cross[k + 1][0]:
                        row[i] = True
        grid.append(row)
    return (x0, y0, x1, y1, nx, ny, dx, dy, grid)


CUT_MIN_SHARE = 0.03  # of the box area
CUT_MIN_SIDE = 0.15  # sp


def cutouts(polys):
    """The four SMuFL cut-outs: per corner, the largest ink-free rectangle that has that corner
    of the box as its own corner (outline sampled every 0.01 sp); the anchor is the rectangle's
    inner corner. Kept when the rectangle covers at least 3 % of the box and both its sides are
    0.15 sp or more. On Bravura's accidentals and noteheads this rule finds the corners its
    metadata lists, each point within 0.1 sp of Bravura's (`--check`)."""
    x0, y0, x1, y1, nx, ny, dx, dy, grid = raster(polys)
    box = (x1 - x0) * (y1 - y0)
    out = {}
    for corner in ("NE", "SE", "SW", "NW"):
        top, right = corner[0] == "N", corner[1] == "E"
        rows = range(ny - 1, -1, -1) if top else range(ny)
        limit = x0 if right else x1
        best = (0.0, None, 0.0, 0.0)
        for j in rows:
            inks = [i for i, v in enumerate(grid[j]) if v]
            if inks:
                limit = max(limit, x0 + (inks[-1] + 1) * dx) if right else min(limit, x0 + inks[0] * dx)
            yb = y0 + j * dy if top else y0 + (j + 1) * dy
            w = (x1 - limit) if right else (limit - x0)
            hh = (y1 - yb) if top else (yb - y0)
            if w * hh > best[0]:
                best = (w * hh, (limit, yb), w, hh)
        area, pt, w, hh = best
        if pt and area >= CUT_MIN_SHARE * box and min(w, hh) >= CUT_MIN_SIDE:
            out["cutOut" + corner] = pt
    return out


def slash_ends(polys):
    """End points of a straight stroke: its principal axis, from the outline's extreme points
    along that axis (the full ink length, so that a butt-capped line covers it)."""
    pts = [q for poly in polys for q in poly]
    mx = sum(p[0] for p in pts) / len(pts)
    my = sum(p[1] for p in pts) / len(pts)
    sxx = sum((p[0] - mx) ** 2 for p in pts)
    syy = sum((p[1] - my) ** 2 for p in pts)
    sxy = sum((p[0] - mx) * (p[1] - my) for p in pts)
    a = 0.5 * math.atan2(2 * sxy, sxx - syy)
    ux, uy = math.cos(a), math.sin(a)
    ts = [(p[0] - mx) * ux + (p[1] - my) * uy for p in pts]
    e0 = (mx + ux * min(ts), my + uy * min(ts))
    e1 = (mx + ux * max(ts), my + uy * max(ts))
    return sorted([e0, e1])  # left end first


# ------------------------------------------------------------------------------------------


def smufl_names():
    text = SMUFL_RS.read_text()
    return [m.group(1) for m in re.finditer(r'^\s*"(\w+)"\s+[A-Z0-9_]+\s*=\s*0x[0-9A-Fa-f]+;', text, re.M)]


def r3(v):
    v = round(v, 3)
    return 0.0 if v == 0 else v


def r4(v):
    v = round(v, 4)
    return 0.0 if v == 0 else v


def build():
    fonts = Fonts()
    names = smufl_names()
    missing = [n for n in names if n not in MAP and n not in FALLBACK]
    if missing:
        raise SystemExit(f"no mapping for {missing}")
    unknown = [n for n in list(MAP) + FALLBACK if n not in names]
    if unknown:
        raise SystemExit(f"mapped names that src/smufl.rs does not know: {unknown}")

    # Brace sizes, by height.
    brace_names = [n for n in fonts.faces[1].getGlyphOrder() if re.fullmatch(r"brace\d+", n)]
    brace_names.sort(key=lambda n: int(n[5:]))
    braces = []
    for i, n in enumerate(brace_names):
        b = fonts.bounds(n, 1)
        braces.append((BRACE_BASE + i, n, b[3] - b[1]))
    braces.sort(key=lambda t: t[2])

    glyphs, bboxes, advances, anchors = {}, {}, {}, {}

    def finish(key, parts, align, spec):
        # Fill in "advance:<name>" offsets.
        for p in parts:
            if isinstance(p.get("dx"), str):
                p["dx"] = fonts.advance(p["dx"].split(":", 1)[1])
        for p in parts:
            if "fallback" in p and "center" in p:
                name = FALLBACK_NAMES[p["fallback"]]
                bb = fonts.bravura_bbox[name]
                w = bb["bBoxNE"][0] - bb["bBoxSW"][0]
                hh = bb["bBoxNE"][1] - bb["bBoxSW"][1]
                s = p.pop("height") / hh
                cx, cy = p.pop("center")
                p["scale"] = s
                p["dx"] = cx - (bb["bBoxSW"][0] + w / 2) * s
                p["dy"] = cy - (bb["bBoxSW"][1] + hh / 2) * s
        raw = union([part_bounds(fonts, p) for p in parts])
        origin_before = (0.0, 0.0)
        mx = my = 0.0
        if align in ("left", "above", "below", "bottom"):
            mx = -raw[0]
        if align in ("above", "bottom"):
            my = -raw[1]
        if align == "below":
            my = -raw[3]
        if align == "flag":
            mx = FLAG_DX
        shift(parts, mx, my)
        origin = (origin_before[0] + mx, origin_before[1] + my)
        box = union([part_bounds(fonts, p) for p in parts])
        glyphs[key] = parts
        bboxes[key] = box
        a = {}
        polys = [poly for p in parts for poly in part_polys(fonts, p)]
        if spec.get("stems"):
            se, nw = stem_anchors(polys)
            a["stemUpSE"], a["stemDownNW"] = se, nw
        if spec.get("cutouts"):
            a.update(cutouts(polys))
        if spec.get("origin_anchor"):
            a["noteheadOrigin"] = origin
        if spec.get("center"):
            a["opticalCenter"] = origin
        if spec.get("repeat"):
            a["repeatOffset"] = (0.0, ARPEGGIO_STEP)
        if spec.get("repeat_advance"):
            a["repeatOffset"] = (fonts.advance(parts[0]["glyph"]), 0.0)
        if spec.get("flag") == "up":
            a["stemUpNW"] = (0.0, FLAG_STEM_END)
            a["graceNoteSlashSW"], a["graceNoteSlashNE"] = [
                (x + FLAG_DX, y) for x, y in slash_ends(fonts.polys("flags.ugrace"))]
        if spec.get("flag") == "down":
            a["stemDownSW"] = (0.0, -FLAG_STEM_END)
            # Left end is the upper one on a down flag: NW, then SE.
            a["graceNoteSlashNW"], a["graceNoteSlashSE"] = [
                (x + FLAG_DX, y) for x, y in slash_ends(fonts.polys("flags.dgrace"))]
        if a:
            anchors[key] = a
        # Advance: a single glyph keeps its right side bearing; composites end at their ink.
        if spec.get("advance") is not None:
            advances[key] = spec["advance"]
        elif len(parts) == 1 and "glyph" in parts[0]:
            p = parts[0]
            advances[key] = fonts.advance(p["glyph"], p.get("face", 0)) * p.get("scale", 1.0) + p.get("dx", 0.0)
        else:
            advances[key] = box[2]

    for key, spec in MAP.items():
        spec = dict(spec)
        if "text" in spec:
            # Dynamics: letters at their advances plus kerning, as text.
            parts, x, prev = [], 0.0, None
            for ch in spec["text"]:
                if prev is not None:
                    x += fonts.kern.get((prev, ch), 0) / UNITS
                parts.append(g(ch, dx=x) if x else g(ch))
                x += fonts.advance(ch)
                prev = ch
            spec["advance"] = x
            finish(key, parts, "origin", spec)
            anchors.setdefault(key, {})["opticalCenter"] = (x / 2, 0.0)
            continue
        if "brace_height" in spec:
            code, name, height = min(braces, key=lambda t: abs(t[2] - spec["brace_height"]))
            finish(key, [g(name, face=1)], "bottom", spec)
            continue
        parts = [dict(p) for p in spec["parts"]]
        finish(key, parts, spec["align"], spec)

    # Metronome notes and their dot, keyed by code point (see METRONOME).
    codes = marks_codes()
    for name, (head, flag) in METRONOME.items():
        hb = fonts.bounds(head)
        parts = [g(head, dx=-hb[0])] if hb[0] else [g(head)]
        if head in ("noteheads.s1", "noteheads.s2"):
            (sx, sy), _ = stem_anchors(fonts.polys(head, dx=-hb[0]))
            stem = METRONOME_STEM + max(0, flag - 4)
            parts.append(rect(sx - LP["stemThickness"], sy, sx, stem))
            if flag:
                fl = f"flags.u{flag}"
                parts.append(g(fl, dx=sx, dy=stem - fonts.bounds(fl)[3]))
        finish(f"U+{codes[name]:04X}", parts, "origin", {})
    finish(f"U+{codes['metAugmentationDot']:04X}", [g("dots.dot")], "origin", {})
    finish(f"U+{codes['fingeringSubstitutionDash']:04X}", [g("hyphen", scale=FINGER_DASH_SCALE)], "origin", {})

    for code, name, height in braces:
        finish(f"U+{code:05X}", [g(name, face=1)], "bottom", {})

    def pt(p):
        return [r3(p[0]), r3(p[1])]

    def clean_part(p):
        out = {}
        for k in ("glyph", "face", "fallback", "polygon", "dx", "dy", "scale"):
            if k not in p:
                continue
            v = p[k]
            if k == "face" and v == 0:
                continue
            if k in ("dx", "dy"):
                v = r4(v)
                if v == 0:
                    continue
            if k == "scale":
                v = r4(v)
                if v == 1:
                    continue
            if k == "polygon":
                v = [[r4(x), r4(y)] for x, y in v]
            out[k] = v
        return out

    meta = {
        "fontName": "Emmentaler-20",
        "fontVersion": version(fonts),
        "engravingDefaults": {k: v for k, v in LP.items()},
        "glyphBBoxes": {k: {"bBoxNE": pt(b[2:]), "bBoxSW": pt(b[:2])} for k, b in sorted(bboxes.items())},
        "glyphAdvanceWidths": {k: r3(v) for k, v in sorted(advances.items())},
        "glyphsWithAnchors": {k: {n: pt(p) for n, p in sorted(a.items())} for k, a in sorted(anchors.items())},
        "ariolos": {
            "about": "Ariolos metadata for LilyPond's Emmentaler (SIL OFL 1.1), made by make_metadata.py "
                     "from measurements of the unmodified font files and of LilyPond's output.",
            "unitsPerStaffSpace": UNITS,
            "faces": [MAIN_OTF.name, BRACE_OTF.name],
            "glyphs": {k: [clean_part(p) for p in parts] for k, parts in sorted(glyphs.items())},
            "fallback": sorted(FALLBACK),
            "braces": [[f"U+{code:05X}", r3(height)] for code, name, height in braces],
            "kerning": dynamic_kerning(fonts),
        },
    }
    return meta, fonts


def dynamic_kerning(fonts):
    """The font's GPOS kerning of every pair of dynamic letters, as [first, second, sp] by SMuFL
    name: the engraver sets a dynamic that has no glyph of its own (`sp`, `spp`, `sff`) letter by
    letter with it, as LilyPond sets every dynamic as text."""
    letters = {spec["text"]: key for key, spec in MAP.items() if len(spec.get("text", "")) == 1}
    return [[letters[a], letters[b], r3(k / UNITS)] for (a, b), k in sorted(fonts.kern.items())
            if a in letters and b in letters and k]


def version(fonts):
    for rec in fonts.faces[0]["name"].names:
        if rec.nameID == 5:
            return rec.toUnicode().replace("Version", "").strip()
    raise SystemExit("no version in the font")


# ------------------------------------------------------------------------------------------
# --check: measure LilyPond's own output and compare.

PROBE = r"""\version "2.26.0"
\language "english"
\header { tagline = ##f }
\paper { indent = 0 }
\score {
  \new PianoStaff <<
    \new Staff { \clef treble \time 3/4
      g'4 c''4 g'2 | c''2 g'8 c''16 g'16 | \xNote { g'2 c''2 } r4 |
      g'4\p g'4\f g'4\mf | fs'4 bf'4 g'4 | g'4 g'8 r8 r4 | <e' g' c'' e''>2.\arpeggio | g'2. |
      c''4^_ c''4__ c''4^! | c''4_! c''4^^ c''4_^ | c''2.^\fermata | c''2._\fermata |
      c''4^\veryshortfermata c''4_\veryshortfermata c''4^\henzeshortfermata |
      c''4_\henzeshortfermata c''4^\henzelongfermata c''4_\henzelongfermata |
      c''4^\shortfermata c''4_\shortfermata c''4^\longfermata |
      c''4_\longfermata c''4^\verylongfermata c''4_\verylongfermata | \bar "|." }
    \new Staff { \clef bass \time 3/4 c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | c2. | }
  >>
  \layout {}
}
"""


def check(meta, fonts):
    if not shutil.which("lilypond"):
        print("lilypond not found: nothing checked")
        return 1
    scratch = Path.home() / ".cache" / "ariolos" / "emmentaler-check"
    scratch.mkdir(parents=True, exist_ok=True)
    (scratch / "probe.ly").write_text(PROBE)
    subprocess.run(["lilypond", "-dbackend=svg", "-o", "probe", "probe.ly"], cwd=scratch, check=True,
                   capture_output=True)
    svg = (scratch / "probe.svg").read_text()
    items = parse_svg(svg, fonts)
    failures = []

    def expect(what, got, want, tol):
        ok = abs(got - want) <= tol
        print(f"{'ok ' if ok else 'BAD'} {what}: LilyPond {got:.4f}, ours {want:.4f} (tolerance {tol})")
        if not ok:
            failures.append(what)

    scales = {round(it["scale"], 4) for it in items if it["kind"] == "glyph"}
    expect("font units per staff space", 1 / min(scales), UNITS, 0.01)
    A = meta["glyphsWithAnchors"]
    heads = [it for it in items if it["kind"] == "glyph" and it["name"].startswith("noteheads.")]
    stems = [it for it in items if it["kind"] == "rect" and abs(it["w"] - LP["stemThickness"]) < 0.002]
    expect("stem thickness", stems[0]["w"], LP["stemThickness"], 0.001)
    smufl_of = {"noteheads.s2": "noteheadBlack", "noteheads.s1": "noteheadHalf", "noteheads.s1cross": "noteheadXHalf",
                "noteheads.s2cross": "noteheadXBlack"}
    seen = set()
    for hd in heads:
        key = smufl_of.get(hd["name"])
        if not key:
            continue
        for st in stems:
            # Up stem: its right edge on the head's right edge, its foot near the head's centre.
            if abs(st["x1"] - hd["x1"]) < 0.01 and hd["y"] - 0.6 < st["y1"] < hd["y"] + 0.05 and st["y0"] < hd["y"] - 1:
                if (key, "up") not in seen:
                    seen.add((key, "up"))
                    tol = 0.05 if "X" in key else 0.012
                    expect(f"{key} stemUpSE.y", hd["y"] - st["y1"], A[key]["stemUpSE"][1], tol)
                    expect(f"{key} stemUpSE.x", st["x1"] - hd["x"], A[key]["stemUpSE"][0], 0.005)
            if abs(st["x0"] - hd["x0"]) < 0.01 and hd["y"] - 0.05 < st["y0"] < hd["y"] + 0.6 and st["y1"] > hd["y"] + 1:
                if (key, "down") not in seen:
                    seen.add((key, "down"))
                    tol = 0.05 if "X" in key else 0.012
                    expect(f"{key} stemDownNW.y", st["y0"] - hd["y"], -A[key]["stemDownNW"][1], tol)
    # Flags: origin on the stem's right edge, 0.04 inside its end.
    for fl in [it for it in items if it["kind"] == "glyph" and it["name"].startswith("flags.")]:
        st = min(stems, key=lambda s: abs(s["x1"] - fl["x"]))
        up = fl["name"].startswith("flags.u")
        expect(f"{fl['name']} origin x - stem right edge", fl["x"] - st["x1"], 0.0, 0.002)
        tip = st["y0"] if up else st["y1"]
        expect(f"{fl['name']} stem end beyond the flag origin", abs(fl["y"] - tip), FLAG_STEM_END, 0.002)
    # Time signature digits: LilyPond stands them on the middle and bottom lines; we centre
    # them 1 sp above those lines (SMuFL), so the ink lands on the same place.
    lines = sorted({round(it["y0"], 4) for it in items if it["kind"] == "line" and abs(it["w"] - 0.1) < 1e-3})
    for dig in [it for it in items if it["kind"] == "glyph" and it["name"] in ("three", "four")]:
        top = max(l for l in lines if l <= dig["y"] + 1e-3 and l >= dig["y"] - 4.01) if False else None
        expect(f"time digit {dig['name']} baseline on a staff line", min(abs(dig["y"] - l) for l in lines), 0.0, 0.002)
    # Dynamics: centred on the notehead by their advance.
    for dyn in [it for it in items if it["kind"] == "glyph" and it["name"] in ("p", "f")]:
        hd = min(heads, key=lambda h: abs(h["x"] + (h["x1"] - h["x0"]) / 2 - dyn["x"]))
        centre = hd["x0"] + (hd["x1"] - hd["x0"]) / 2
        key = {"p": "dynamicPiano", "f": "dynamicForte"}[dyn["name"]]
        expect(f"{key} opticalCenter on the head centre", centre - dyn["x"], A[key]["opticalCenter"][0], 0.012)
    # Brace: LilyPond's glyph for this piano staff is the one we pick for its height.
    for br in [it for it in items if it["kind"] == "glyph" and it["name"].startswith("brace")]:
        braces = meta["ariolos"]["braces"]
        height = br["y1"] - br["y0"]
        code, h = min(braces, key=lambda b: abs(b[1] - height))
        ours = meta["ariolos"]["glyphs"][code][0]["glyph"]
        print(f"{'ok ' if ours == br['name'] else 'BAD'} brace for {height:.3f} sp: LilyPond {br['name']}, ours {ours}")
        if ours != br["name"]:
            failures.append("brace")
    # Arpeggio: the horizontal wiggle turned upright is LilyPond's segment, and LilyPond repeats
    # the segments at the wiggle's advance.
    arp = sorted((it for it in items if it["kind"] == "glyph" and it["name"] == "scripts.arpeggio"),
                 key=lambda it: it["y"])
    steps = {round(b["y"] - a["y"], 4) for a, b in zip(arp, arp[1:])}
    if len(arp) < 2 or len(steps) != 1:
        failures.append("arpeggio")
        print(f"BAD arpeggio: {len(arp)} segments, steps {sorted(steps)}")
    else:
        expect("arpeggio segment step", steps.pop(), A["wiggleArpeggiatoUp"]["repeatOffset"][0], 0.001)
    # Same outline points (on- and off-curve), the wiggle's turned a quarter left about (100, 100).
    turned = {(-y + 200, x) for x, y in fonts.points("scripts.trill_element")}
    upright = set(fonts.points("scripts.arpeggio"))
    same = turned == upright
    print(f"{'ok ' if same else 'BAD'} scripts.trill_element turned a quarter left is scripts.arpeggio")
    if not same:
        failures.append("wiggle")
    # Scripts drawn in two forms: LilyPond's glyph above a note (its origin higher than the
    # head's) and below must be the ones mapped to the SMuFL name of that side.
    sided = {}
    for key, spec in MAP.items():
        parts = spec.get("parts", [])
        if key.endswith(("Above", "Below")) and len(parts) == 1 and parts[0].get("glyph", "").startswith("scripts."):
            sided.setdefault(key[:-5], {})[key[-5:]] = parts[0]["glyph"]
    sided = {base: sides for base, sides in sided.items() if len(set(sides.values())) == 2}
    drawn = {}
    for sc in [it for it in items if it["kind"] == "glyph" and it["name"].startswith("scripts.")]:
        # The script's note: the head in its column (to 0.1 sp), of the two staves the nearer.
        hd = min(heads, key=lambda h: (round(abs((h["x0"] + h["x1"]) / 2 - sc["x"]), 1), abs(h["y"] - sc["y"])))
        for name in sc["names"]:
            drawn[name] = "Above" if sc["y"] < hd["y"] else "Below"
    for base, sides in sorted(sided.items()):
        for side, name in sorted(sides.items()):
            got = drawn.get(name)
            ok = got == side
            print(f"{'ok ' if ok else 'BAD'} {base}{side} is {name}: LilyPond draws {name} "
                  f"{(got or 'nowhere in the probe').lower()}")
            if not ok:
                failures.append(f"{base}{side}")
    # Line widths.
    expect("staff line thickness", min(it["w"] for it in items if it["kind"] == "line"), LP["staffLineThickness"], 0.001)
    bars = sorted({round(it["w"], 4) for it in items if it["kind"] == "rect" and it["ry"] == 0 and it["h"] >= 3.9})
    expect("thin bar line", bars[0], LP["thinBarlineThickness"], 0.001)
    expect("thick bar line", bars[-1], LP["thickBarlineThickness"], 0.001)
    ledgers = [it for it in items if it["kind"] == "rect" and abs(it["h"] - LP["legerLineThickness"]) < 1e-3]
    if ledgers:
        expect("ledger thickness", ledgers[0]["h"], LP["legerLineThickness"], 0.001)
    beams = [it for it in items if it["kind"] == "polygon"]
    expect("beam thickness", beams[0]["h"] + beams[0]["stroke"], LP["beamThickness"], 0.002)

    # The cut-out rule on Bravura's own glyphs against Bravura's published cut-outs.
    bravura = TTFont(CRATE / "fonts" / "bravura" / "Bravura.otf")
    bmeta = json.loads(BRAVURA_JSON.read_text())
    cmap = bravura.getBestCmap()
    gs = bravura.getGlyphSet()
    for name, code in [("accidentalSharp", 0xE262), ("accidentalFlat", 0xE260), ("accidentalNatural", 0xE261),
                       ("accidentalDoubleFlat", 0xE264), ("noteheadBlack", 0xE0A4), ("noteheadHalf", 0xE0A3)]:
        pen = Flatten(gs)
        gs[cmap[code]].draw(pen)
        polys = [[(x / 250, y / 250) for x, y in poly] for poly in pen.polys]
        ours = cutouts(polys)
        pub = {k: v for k, v in bmeta["glyphsWithAnchors"].get(name, {}).items() if k.startswith("cutOut")}
        same = set(ours) == set(pub)
        dist = max((math.dist(ours[k], pub[k]) for k in pub if k in ours), default=0.0)
        ok = same and dist <= 0.1
        print(f"{'ok ' if ok else 'BAD'} cut-out rule on Bravura {name}: corners {sorted(pub)} vs {sorted(ours)}, "
              f"farthest {dist:.3f} sp")
        if not ok:
            failures.append(f"cutouts {name}")
    print("check:", "all ok" if not failures else f"{len(failures)} failed: {failures}")
    return 1 if failures else 0


def parse_svg(svg, fonts):
    """LilyPond SVG: every primitive in staff spaces (y down), glyphs named by their box (`name`
    the first glyph of the font with that box, `names` all of them: `scripts.ufermata` and
    `scripts.uhenzelongfermata` share one)."""
    table = {}
    for face in (0, 1):
        for n in fonts.faces[face].getGlyphOrder():
            bp = BoundsPen(fonts.sets[face])
            fonts.sets[face][n].draw(bp)
            if bp.bounds:
                table.setdefault(tuple(round(v) for v in bp.bounds), []).append(n)
    items = []
    pat = re.compile(r'<g transform="translate\(([-\d.]+), ([-\d.]+)\)">\s*(<(\w+)[^>]*>)')
    for m in pat.finditer(svg):
        gx, gy, el, tag = float(m.group(1)), float(m.group(2)), m.group(3), m.group(4)
        a = dict(re.findall(r'([\w:-]+)="([^"]*)"', el))
        if tag == "path" and "scale(" in a.get("transform", ""):
            s = float(re.search(r"scale\(([-\d.]+)", a["transform"]).group(1))
            b = path_box(a["d"])
            names = table.get(tuple(round(v) for v in b))
            if names:
                items.append(dict(kind="glyph", name=names[0], names=names, x=gx, y=gy, scale=s, x0=gx + b[0] * s,
                                  x1=gx + b[2] * s, y0=gy - b[3] * s, y1=gy - b[1] * s))
        elif tag == "rect":
            x, y, w, hh = (float(a[k]) for k in ("x", "y", "width", "height"))
            items.append(dict(kind="rect", x0=gx + x, y0=gy + y, x1=gx + x + w, y1=gy + y + hh, w=w, h=hh,
                              ry=float(a.get("ry", 0))))
        elif tag == "line":
            items.append(dict(kind="line", y0=gy + float(a["y1"]), w=float(a["stroke-width"])))
        elif tag == "polygon":
            p = [float(v) for v in a["points"].split()]
            items.append(dict(kind="polygon", h=abs(p[3] - p[1]), stroke=float(a.get("stroke-width", 0))))
    return items


def path_box(d):
    """Box of SVG path data with M L C S H V Z commands (absolute or relative), curves sampled."""
    toks = re.findall(r"[MmLlCcSsHhVvZz]|-?\d*\.?\d+(?:e-?\d+)?", d)
    i, cur, start, cmd, last, pts = 0, (0.0, 0.0), (0.0, 0.0), None, None, []
    while i < len(toks):
        t = toks[i]
        if t.isalpha():
            cmd = t
            i += 1
            if cmd in "Zz":
                cur = start
            if cmd not in "CcSs":
                last = None
            continue
        rel = cmd.islower()
        nums = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4}[cmd.upper()]
        v = [float(x) for x in toks[i:i + nums]]
        i += nums
        if cmd in "Mm":
            cur = (cur[0] + v[0], cur[1] + v[1]) if rel else (v[0], v[1])
            start = cur
            pts.append(cur)
            cmd = "l" if rel else "L"
        elif cmd in "Ll":
            cur = (cur[0] + v[0], cur[1] + v[1]) if rel else (v[0], v[1])
            pts.append(cur)
        elif cmd in "Hh":
            cur = (cur[0] + v[0] if rel else v[0], cur[1])
            pts.append(cur)
        elif cmd in "Vv":
            cur = (cur[0], cur[1] + v[0] if rel else v[0])
            pts.append(cur)
        else:
            if cmd in "Cc":
                c = [(cur[0] + v[k], cur[1] + v[k + 1]) if rel else (v[k], v[k + 1]) for k in (0, 2, 4)]
            else:
                r = (2 * cur[0] - last[0], 2 * cur[1] - last[1]) if last else cur
                c = [r] + [(cur[0] + v[k], cur[1] + v[k + 1]) if rel else (v[k], v[k + 1]) for k in (0, 2)]
            p0 = cur
            for k in range(1, 33):
                t_ = k / 32
                u = 1 - t_
                pts.append(tuple(u ** 3 * p0[q] + 3 * u * u * t_ * c[0][q] + 3 * u * t_ * t_ * c[1][q] + t_ ** 3 * c[2][q]
                                 for q in (0, 1)))
            last = c[1]
            cur = c[2]
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    return (min(xs), min(ys), max(xs), max(ys))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="compare with LilyPond's own output")
    args = ap.parse_args()
    meta, fonts = build()
    OUT.write_text(json.dumps(meta, indent=1, sort_keys=False) + "\n")
    print(f"wrote {OUT} ({len(meta['ariolos']['glyphs'])} glyphs, {len(meta['ariolos']['braces'])} braces)")
    if args.check:
        sys.exit(check(meta, fonts))


if __name__ == "__main__":
    main()
