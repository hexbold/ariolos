# Emmentaler (LilyPond's music font)

`emmentaler-20.otf` (design size for a 20 pt staff, our default 1.75 mm staff space) and
`emmentaler-brace.otf` come unmodified from LilyPond 2.26.0 (name table "Version 2.26.0"):
no subsetting, renaming or re-encoding.

Licence: LilyPond's font is dual-licensed, GPL with a font exception or the SIL Open Font
License 1.1, with the Reserved Font Names "Emmentaler" and "Feta". We use it under the **OFL**
option; `LICENSE.OFL` is LilyPond's copy of that licence. A modified or subset font file must
not carry those names (OFL 2.5, 2.6); outlines inside our SVG and PDF output are documents, not
font files, and are fine.

`emmentaler-20.json` is not part of LilyPond: SMuFL metadata in the shape `src/font.rs`
reads, made by `make_metadata.py` from glyph names and from measurements of the outlines and
of LilyPond's output. The `engravingDefaults` block (line widths and gaps) holds LilyPond's
default line widths for this font, measured on its output. Regenerate and compare
with LilyPond (needs fontTools):

```bash
python3 fonts/emmentaler/make_metadata.py --check
```

How it is made (details in the script):
- **Mapping by name.** Every SMuFL glyph in `src/smufl.rs` maps to Emmentaler glyphs by name
  (`noteheadBlack` -> `noteheads.s2`, `gClef` -> `clefs.G`, `flag8thUp` -> `flags.u3`,
  `timeSig4` -> `four`). Emmentaler's own code points are LilyPond's private use area, not
  SMuFL's, and are never used.
- **Units.** 250 font units per staff space: LilyPond's SVG draws every Emmentaler outline at
  scale 0.004 with the staff space as its unit; the 326-unit black head is 1.304 sp there.
- **Registration.** Moved to SMuFL's where Emmentaler differs: time-signature digits centred on
  their origin (Emmentaler's stand on it); marks above on, marks below under the baseline;
  accidentals, shorter rests and the breve without a left side bearing; flags with their origin
  on the stem's left edge; braces standing on their origin.
- **Anchors.** Stems: on the head's edge at the middle of the ink one font unit inside it
  (LilyPond: 0.186/0.259 sp from the centre for black/half heads, ours 0.183/0.260; X heads
  0.294, ours 0.324). Flags: LilyPond's flag origin is the stem's right edge, the stem end 0.04
  sp beyond it. Grace slash: the ends of `flags.ugrace`/`dgrace`, which LilyPond draws at the
  flag's origin. Cut-outs: per corner, the largest ink-free rectangle (kept from 3 % of the box
  and 0.15 sp a side); on Bravura's glyphs the same rule finds Bravura's corners. Dynamics:
  `opticalCenter` is the middle of the advance, which LilyPond centres on the note.
- **Arpeggio wiggle.** `wiggleArpeggiatoUp` is `scripts.trill_element`, which is exactly
  `scripts.arpeggio` turned a quarter (`--check` compares the outline points); its advance,
  1.0 sp, is the `repeatOffset` and the step at which LilyPond repeats arpeggio segments.
- **Scripts by picture.** LilyPond's ornaments and fermatas that SMuFL names after other
  traditions map to the SMuFL glyph of the same picture: `scripts.prallprall` is
  `ornamentTremblement`, `scripts.prallup` `ornamentPrecompTrillSuffixDandrieu`,
  `scripts.upprall` `ornamentPrecompSlideTrillDAnglebert` and so on (`make_metadata.py`, checked
  by sight against Bravura's glyphs), `scripts.varcoda` `codaSquare`, `scripts.open` and
  `scripts.halfopen` `brassMuteOpen` and `brassMuteHalfClosed`, `scripts.stopped`
  `brassMuteClosed`, `scripts.espr` the soft accent (at 0.75 of its size: 3.8 sp wide, it would
  climb over its neighbour on the next quarter note), `scripts.ustaccatissimo` also the wedge.
  The bowings are `scripts.uupbow` and `scripts.udownbow` on both sides (the `d` forms are the
  signs turned, which the engraver does not draw); `scripts.snappizzicato` stands for both
  snap pizzicato forms, stroke up, as LilyPond draws it. `--check` finds the `u` and `d`
  forms of the fermatas where LilyPond draws them, the short, long and very long ones included
  (`scripts.ufermata` and `scripts.uhenzelongfermata` share one box, so either name stands for
  it).
- **Composites.** Dynamics such as `mf` are set with the font's advances and GPOS kerning,
  "Ped." is `pedal.Ped` plus `pedal..`, octave clefs add Bravura's `clef8` where LilyPond's
  text "8" stands; tremolo strokes, multi-measure-rest bars and the natural-flat/sharp pairs are
  drawn to LilyPond's measured geometry.
- **Kerning.** The GPOS kerning of the dynamic letters (`s` `p` 0.348 sp, `f` `f` -0.152) is in
  `ariolos.kerning`, so the engraver sets `sp`, `spp` and `sff`, which have no glyph of their
  own, letter by letter as LilyPond sets them.
- **Fallback to Bravura:** `noteheadXDoubleWhole`, `tuplet0`-`tuplet9`, `tupletColon`.
- **Braces.** All 576 sizes of `emmentaler-brace.otf` get code points U+F0000 onwards;
  `Font::brace_glyph(height)` picks the closest (LilyPond's own choice for its piano staff).
- **Lookup by name** needs ttf-parser's `glyph-names` feature (`Cargo.toml`).
- **Engraving defaults** are LilyPond's line widths as drawn in its output (staff line 0.1,
  stem 0.13, beam 0.48, ledger 0.2, bar lines 0.19/0.6, ties and slurs 0.08 to 0.17).
