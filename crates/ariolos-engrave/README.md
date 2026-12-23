# ariolos-engrave

Ariolos engraves [strict notation](../../docs/notation.md)
as SVG for the editor and PDF for print. Each drawn item has an address for
source selection. The native CLI reads a complete score from standard input.

```sh
ariolos score check --ly < score.ly
ariolos score engrave --ly --font emmentaler < score.ly > score.json
ariolos score pdf --ly --font bravura < score.ly > score.pdf
```

The engraver covers the written constructs of strict notation v1,
including all 15 clefs, staff-wide octave brackets, glissandi and trill spans.
For crossed voices the beam search keeps clear of the other voice's noteheads and
accidentals. If only the left chord is dotted its dots stay between the two chords.
With both chords dotted the dots share a column. See
`tests/fixtures/m4/crossed-voices-beam*.ly` and `dot-beside-crossed-note.ly`.

The [known gaps](#known-gaps) track engraving quality. Strict input goes through the
same written-event model as engraving. Render success alone does not check the strict
file structure.

## Pipeline

Each request lays out the piece. The table records the inputs that would invalidate
each stage for future incremental editing. Within a request the renderer reuses the
parsed font and passes slices of the shared columns to the individual systems.

| Stage | Input | Output | Potential cache key | Scope |
|---|---|---|---|---|
| 1 Front | `ariolos-score` model | engraving IR: staves, voices, measures, events | bar text | bar |
| 1b Combine (display option) | engraving IR + the pairs asked for | the IR with each player pair on one staff: one voice or two per stretch, labels, the second staff merged | IR + pairs | piece |
| 2 Notation | measure IR + state entering it (clef, key, time) | printed accidentals, beam groups, stem directions, tuplet brackets, rest positions | measure content + entering state | measure |
| 3 Columns | notation of one measure, all staves | rhythmic columns: head/accidental/dot/ledger layout, column extents, springs and rods | measure + font + staff size | measure |
| 4 Breaking | per-measure spacing records | line breaks (dynamic programming over measure ends) | widths, line width | global, cheap |
| 5 Systems | one line of measures | justified x, stems, beams, flags, ties, slurs, marks, skylines, staff distances | the line's measures + width | system |
| 6 Pages | system heights | page breaks, system positions | heights, page size | global, cheap |
| 7 Scene | everything above | glyphs, lines, paths, text, each with role, element id and address ("Addresses") | system | system |
| 8 Output | scene | SVG (one group per system), PDF, scene dump | scene | system |

Breaking works on measure widths and page placement on system heights. In the
reply of `score engrave`, SVG, anchors and measure boxes are serialized one page at a time.
The full scene is retained, and a regular request still returns one JSON string.
`score engrave --ly --check` uses the same serializer with a byte counter.

Code (`src/layout/`, one algorithm per file behind a small function API):

| file | stage | entry point |
|---|---|---|
| `mod.rs` | orchestration, `Options` (view, page, staff size, density, fit, hiding) | `layout(piece, notated, font, opts)`, `layout_report`, `layout_outcome` (with the paper advice) |
| `columns.rs` | 3: columns, heads, seconds, voice shifts, accidentals, dots, ledgers, rests | `measure_columns` |
| `spacing.rs` | 3: springs, rods, duration table, bar lines, prefatory widths | `measure_spacing`, `prefatory`, `duration_space` |
| `breaking.rs` | 4: line breaks (DP), force per line, room at the line end for the texts that reach past it | `break_lines`, `solve_force`, `line_tail` |
| `system.rs` | 5, 7: drawing a system, staff distances (skylines), braces | `draw` |
| `stems.rs`, `beams.rs`, `ties.rs` | 5: stem ends, beam geometry, tie shapes | `unbeamed_tip`, `beams::layout`, `ties::path` |
| `pages.rs` | 6: pages, title block, endless strip | `paginate`, `endless` |
| `paper.rs` | 6: paper sizes A4, B4, A3, A2, Letter, Legal and Tabloid, portrait or landscape; margins and indent scaled from A4's with the paper, so the white around the music keeps its proportions; the larger papers offered for each | `Paper::oriented`, `Paper::larger` |
| `fit.rs` | 6: the largest staff size, on a 0.01 mm grid down to 1.23 mm, at which the score fits its paper; the larger-paper advice | `fit::search`, `fit::Advice` (through `layout_outcome`) |
| `slurs.rs` | 5: slurs: pairing, direction, ends, a curve with two free heights fitted to the notes | `slurs::draw` |
| `ottavas.rs` | Staff-wide octave settings, labels and continuation brackets | `prepare`, `line_end_reach`, `draw` |
| `glissandi.rs` | Consecutive single notes of one voice, including grace notes | `collect`, `space`, `draw` |
| `trills.rs` | Trill endpoints, minimum room and continued lines | `collect`, `rods`, `reach`, `draw` |
| `tuplets.rs` | 5: tuplet numbers and brackets | `tuplets::draw` |
| `marks.rs`, `outside.rs` | 5: articulations, fingerings and finger changes, dynamics and hairpins in rows, texts, tempo, rehearsal and pedal marks, texts and signs at bar lines; lanes placed by skylines; hairpins paired with their ends per stream and `<< \\ >>` branch; how far texts reach past a line's end | `marks::draw`, `marks::lane_rods`, `marks::edge_rods`, `marks::spacer_rods`, `marks::spanners`, `marks::line_end_reach` |
| `view.rs` | 5: the placed notes of a system for the stages after ties | `SystemView` |
| `labels.rs` | 5: instrument and group names (one column per nesting level), system bar, braces, brackets; per-system indents known before breaking | `Labels::new`, `Labels::draw` |
| `lyrics.rs` | 5: syllables, elisions, hyphens, extenders, verse labels; spacing rods for words and labels | `lyrics::draw`, `lyrics::rods`, `lyrics::start_rods` |
| `voltas.rs` | 5: volta brackets of repeat endings (top staff, broken across lines, nested ones in rows) and repeat counts | `voltas::draw` |
| `visibility.rs` | 5: which staves a system shows (resting staves hidden, merged staves never) | `Visibility::shown` |

Outside `layout/`: `combine.rs` (1b: player pairs on one staff, a pure IR pass, `combine::apply`);
`checks.rs` holds the scene invariants (overlaps, accidentals by their outline, stems on heads,
heads on the grid, x order by onset, line width, part labels clear, dynamics, hairpins and texts
clear of each other, a dynamic drawn as one glyph by its letters as the rows place it, texts
ending by the staff lines); `examples/engrave.rs` is a command-line example (its flags in its
doc comment, the display setting among them: `--paper`, `--landscape`, `--fit`, `--staff-space-mm`,
`--hide-empty`, `--combine`, `--pair`, `--combine-skip`).

For future incremental updates, a local change invalidates its measure and any
outgoing notation state. Changes such as clefs, ties or an octave bracket can
affect subsequent systems. The line breaker accepts previous line starts via
`break_lines_sticky`. The CLI currently has no previous layout to reuse.

## Addresses

Every scene item carries an address (`scene::Addr`): what in the source it shows, so the editor
can select it on a click.
Addresses are built from what the IR knows, written as text by `Engraving::address`, in the dump
(after the staff field, version 2) and in the score view's SVG (`data-a`). Indices count from 0. A
system that shows only some of the staves (hidden or merged staves) ends its `SYSTEM` line in the
dump with ` staves=<ids>`, the staff numbers of its `staff_tops` (`System::staves`); without it the
system shows every staff.

| address | what | items |
|---|---|---|
| `n:upper.12:3` | event 3 of bar variable `upper.12` (element id) | rest, stem, flag, dots, grace slash |
| `n:upper.12:3/h1` | head 1 of the chord (source order) | head, its accidental |
| `n:upper.12:3/m2` | post-event 2 (`Event::marks`; `\breathe` and `\caesura` are marks of the event before them) | articulation, fingering (all glyphs of a finger change), breath mark or caesura, dynamic (all letters of one set letter by letter), hairpin and `cresc.` (also continued after a break), text (every run of a styled text), slur (its `(`), tremolo, arpeggio, pedal mark and line, glissando and trill line |
| `n:upper.12:3/t1` | the tie leaving head 1 | both halves when split at a system break or clef change |
| `n:upper.12:3/beam`, `/tuplet` | the beam group, the `\tuplet` starting at this event | beams, tuplet number and bracket |
| `n:fla.12:0/label` | the part label of a combined pair on this event (derived) | "a2", "1.", "2." |
| `l:0:5`, `/hyphen`, `/extender`, `/stanza` | syllable 5 of lyric line 0 (`Piece::lyrics`) | syllable (all text runs and elision signs), its hyphens, its extender (also continued), its verse label |
| `m:12` | measure with bar label 12 | bar number, system start bar (derived) |
| `m:12/tempo`, `/tempo.0`, `/mark` | `\tempo` at the measure's start or inside it (`tempo_changes`), `\mark` or `\sectionLabel` | tempo, rehearsal mark |
| `m:12/mark.0` | bar mark 0 of the measure (`Measure::bar_marks`): `\textMark`, `\segnoMark` at its start, `\textEndMark`, `\jump`, `\fine`, `\codaMark` at its end | text mark (each run of its text), rehearsal mark (each sign of a segno or coda) |
| `m:12/clef@1`, `/clef@1.0`, `/key@1`, `/time` | clef of staff 1 at the start, clef change 0 inside the measure, key, time | clef, key signature with its naturals, time signature |
| `m:12/ottava@1`, `/ottava@1.0` | `\ottava` on staff 1 at the start or change 0 inside the measure | number, bracket and its continuations |
| `m:12/bar` | the bar line after the measure (`\bar`) | bar lines that are no repeat sign |
| `r:0/start`, `/end`, `/e1`, `/e0/end` | repeat 0 (`Piece::repeats`): `.\|:`, `:\|.` (and the count "3×" over it), the bracket of ending 1, `:\|.` after ending 0 | repeat signs (`:\|.\|:` split between two repeats), repeat counts, volta brackets |
| `s:2`, `s:2/name`, `s:2/short` | staff 2 | staff lines (derived), names |
| `g:0`, `g:0/name`, `g:0/short` | group 0 (`Piece::groups`; piano names sit on their group) | brace, bracket (derived), names |
| `h:title`, `h:piece`, `h:copyright`, ... | header fields (`HeaderField::name`, all eleven) | title block, copyright line |

Derived items (`Addr::derived`; `~` in the dump, `data-derived="1"`) are drawn because of their
owner and are no edit of their own: staff lines (their staff), ledger lines (the head that needs
them), bar numbers and the system start bar (the system's first measure), braces and brackets
(their group), a clef, key or time at a line start that repeats an earlier change and courtesy
changes at a line end (the change), the slur a grace note implies (the grace note), part labels
and the names of a staff that carries a combined pair (no source text says them). Every
event has an element (`Engraving::elements`: drawn events first, then spacers, whose marks have
addresses too). `tests/addresses.rs` checks that every item of every fixture has an address that resolves in the IR and fits its role.

## The score view

`app::reply` is the engraved score view as one JSON document (the protocol of `ariolos score
engrave`, sampled in `docs/architecture.md`): per page the SVG (`svg::app_page_svg`), the click targets
(`anchors`) and the measure boxes (`measures`), plus warnings. `LAYOUT_REVISION` (with the crate
version in `app::engraver_version`) is bumped whenever the same input engraves differently, so
caches keyed by it are rebuilt.

- Anchors (`src/source.rs`, `src/app.rs`): the objects LilyPond's PDF links to its source
  (point-and-click): heads, rests, post-events, ties, tuplets, syllables with hyphens and
  extenders. Each carries LilyPond's `textedit` numbers for the same object: line from 1, column
  in code points, end column = display column (tabs to multiples of 8) + 1, measured on LilyPond
  2.26. Heads come from the parser's own offsets (`Parsed::positions`), recorded by the front
  end (`front::build_with_sources`); post-events, `\tuplet`, tremolos and verses from the
  parser's lexer next to them, list by list, left out where the tokens and the model disagree
  in number. A quoted syllable and a verse label link to their closing quote. Octave brackets link
  to the opening `\ottava` even on continued systems. The line index stores tab
  offsets so that each lookup avoids scanning from the start of the source.
  All runs and elision signs of one syllable share one click target; the label has its own. Not anchored:
  clef, key, time, tempo, rehearsal marks and bar lines (LilyPond links those written in an
  assembly), and objects LilyPond does not link (stems, beams, accidentals, dots).
- Measures: one box per measure per system (`System::measure_x`, from the measure's start to its
  closing bar line, top to bottom staff line padded by 1 sp), `k` the measure index from 0, `n`
  its bar number (pickup 0). With `\repeat`, `k` counts engraved measures (endings included,
  no unfolding).
- Display setting (`app::Display` in `Request::display`, the project's setting mapped by the
  CLI): paper (A4, B4, A3, A2, Letter, Legal, Tabloid; `landscape` turns it), staff size, fit and the endless strip. Fit only shrinks: it engraves
  at the set size first (when that fits, the fixed size's engraving), then estimates the size
  from the shortfall and bisects to 0.02 mm, at most 6 engravings plus one at the floor; it
  counts lone systems taller than the page and bars wider than the line. Below 1.23 mm it never
  goes: there it engraves as the fixed size does (squeezed, `layout.overfull`) and adds
  `layout.fit`. With a setting the reply gains one key, `display` (paper, endless, the engraved
  staff size, the fit's outcome), and bars wider than their line are warned
  (`layout.overfull_width`). `app::pdf` prints the setting as pages (never the strip).
- Larger-paper advice (`layout::layout_outcome`, `fit::Advice`; `app::reply` and the CLI
  `examples/engrave.rs` only, not `app::engrave` or `app::pdf`): a paged engraving that does not
  fit gets one warning after the layout's, with or without a setting (the paper is the
  setting's, else A4). A paper holds the score when
  fit would fit it there (set size the largest, floor `min(1.23 mm, set size)` on the
  0.01 mm grid). That is judged on the paper itself when fit is off (`layout.fit_holds` if it
  holds), then on each larger paper of its family in turn, turned as the page is (`Paper::larger`; `layout.larger_paper`, `at` the first that holds,
  `null` when none); `Outcome::probed` lists the papers engraved. With every staff shown, one
  engraving at the floor judges it, and a larger paper whose estimated size is under `TRY_SHARE`
  (0.95) of the floor is skipped unengraved (the estimate only saves time): up to three more
  engravings. With hiding, the line breaks decide which staves show, so a paper can fail at the
  floor and fit at a larger size: there the fit's own search judges each paper and none is
  skipped.
- Hiding resting staves (`Display::hide_empty`: `off`, `after_first`, `all`; `layout/visibility.rs`):
  a system leaves out the staves that print nothing in it (no note, no mark on a rest, no tuplet
  of notes or rests, no slur, hairpin, `cresc.`, pedal line or lyric extender drawn through it: a
  slur never closed is not drawn, a hairpin or `cresc.` never ended stops at its own bar line,
  each with a warning `layout.unterminated`, and a hairpin ended at a bar's first moment stops at
  the bar line before it; a hairpin of one `<< \\ >>` branch runs to that branch's own end); the
  staves of a brace
  only together; a system in which every staff rests shows them all. `after_first` keeps the
  piece's first system whole, and the endless strip is that system. Brackets span the shown
  staves (none over one), names stay while a staff they name is shown, tempo, rehearsal marks,
  voltas and bar numbers go to the top shown staff, and measure boxes span the shown staves.
  Spacing and the names' room stay the piece's, so the cheapest line breaks stay; but the paged
  view may take one or two lines fewer when that saves a page (`paged_systems`), and shorter
  systems change that choice, so the line breaks and pages may change (with `fit`, also the size
  it finds). The echo gains `hide_empty` when it is not `off`. `tests/hide.rs` checks it on the
  fixtures (`m7/hide-*`) and generated scores.
- Combining player pairs (`Display::combine`, a `combine::Spec`; `src/combine.rs`): pairs found by
  name (Flute 1 and 2, Horns III and IV: winds and brass only) or named by stream, put on the
  first player's staff before the notation, once for the pages, the fit, the strip and the PDF.
  Unison (equal events, marks included) prints one voice and "a2", one player alone that voice and
  "1." or "2.", anything else two voices (player 1 stems up, player 2 down); a hidden twin becomes a
  spacer that keeps its source. Cells also print two voices, without a label, where one voice would
  chatter or lose something: a unison or solo run shorter than a half note between sounding runs;
  notes tied into or out of a two-voice passage; a mark (not a bare `\!`) on a rest or spacer one
  voice would hide, or a pedal mark on a hidden twin; a slur that would lose its start or end, or
  a hairpin or `cresc.` its start; one player's attack under the other's tie into a unison; a unison
  under a slur, crescendo or diminuendo only one player has open there.
  Labels are bold text in the texts lane above the staff with rods like other texts, derived
  (`/label`); the shown staff takes the joined names ("Flutes 1.2", derived), the merged staff is
  never drawn, and with hiding it rests only when both players do. Equal dynamics of the two
  players at one moment are drawn once, and so are equal hairpins and `cresc.` (kind, start and end
  in time, however each ends), before a dynamic drawn at their end; the same holds on every staff,
  for the voices and `<< \\ >>` branches of an uncombined one too. A pair that cannot be
  combined (a staff with more than one voice, a pedal voice counting as one, and the like) stays
  on two staves with a `combine.*` warning; the echo gains `combined` (the pairs applied)
  whenever the setting has `combine`. Anchors stay at the survivors' own tokens; the hidden
  unison twin has none. `tests/combine.rs` checks the pass and the engraving (`m7/combine-*`).
- Warnings (`reply`'s `warnings`, `Engraving::warnings`): the front end's (`front.*`), the
  layout's (`layout.overfull`, and with a setting `layout.fit` and `layout.overfull_width`), the paper advice (`layout.larger_paper`, `layout.fit_holds`; `reply` and the CLI only),
  `combine.*`, and `layout.unterminated` (`layout::unterminated`): one per open trill, slur, hairpin or
  `cresc.` that nothing ends, `at` the bar variable of its start, read from the source before
  combining so every view and setting warns alike. The strict gate maps `front.lyrics_count` to
  `lyrics.count` and treats an unexpected front warning as a failed check.
- Checks: `tests/anchors.rs` (every head and rest of every fixture anchored at its token,
  positions aligned with the marks).

## Units and coordinates

- Layout unit: the staff space (sp). Scene coordinates: x right, y down, sp, origin top-left of
  the page or of the endless strip. Staff size (mm per sp) is an output setting.
- Vertical positions on a staff: steps (half spaces), 0 = middle line, positive = up.
- Time: exact rationals. Floating point only for geometry.
- SMuFL metadata is in sp with y up; the font layer converts once.

## Fonts and output

- Music font: **Emmentaler** 2.26.0 by default (`DEFAULT_FONT`: `engrave()` and the
  command line), LilyPond's font under the SIL OFL 1.1, in `fonts/emmentaler/` with SMuFL
  metadata (`fonts/emmentaler/README.md`). The default for its heavier heads, stems and beams
  and its sized braces; the layout's constants were measured with it.
- Bravura 1.482 (SIL OFL 1.1) stays selectable (`engrave_with_font`, `--font bravura`), with
  its `Bravura.json` from the same release in `fonts/bravura/` with `OFL.txt`. All
  thicknesses, anchors (`stemUpSE`, `stemDownNW`, cut-outs) and bounding boxes come from the
  metadata, so another SMuFL font can replace either; what depends on a glyph's shape (flagged
  stem lengths, braces: one stretched brace or the nearest of many sizes) is measured on the
  outlines per font. Font files ship unmodified (OFL: a modified or subset font must not carry
  the reserved name; outlines inside our output documents are fine).
- Fingerings: Emmentaler has no fingering digits, so both fonts draw Bravura's. The dash of a
  finger change is the font's own: Bravura's `fingeringSubstitutionDash`, in Emmentaler the
  `hyphen` scaled by 2^(-5/6) (reason open).
- Text font: TeX Gyre Schola 2.005 (`fonts/texgyre-schola/`, the four faces copied unmodified
  from LilyPond 2.26.0; GUST Font License = LPPL 1.3c, the README there covers the LPPL clause 6
  conditions for this selection of files): a Century Schoolbook design, drawn for legibility
  in school books, which suits the small texts of a score. `text.rs` measures with kerning; PDFs embed
  subsets with a ToUnicode map (searchable); SVG draws text as outlines (the score view's form, downloads
  and PNGs) or, with `TextMode::Font`, as real `<text>` that needs the font served. Sizes in
  steps of 2^(1/6): title 17.4 pt, subtitle 12.3 pt, text 11 pt at a 20 pt staff (reason open).
- Glyph outlines are read once with `ttf-parser` and cached as paths.
- SVG: one `<defs>` with each used glyph as a `<path>`, instances as `<use>`; one group per
  system; colours via `currentColor`. With `SvgOptions::ids` every item carries its role and
  address (`class`, `data-role`, `data-a`, `data-derived`) and a note's items their element id
  (`data-e`). The score view's form (`svg::app_page_svg`) is compact: `data-role` and `data-a` only, two
  decimals, glyphs placed by `x`/`y`, a staff's lines in one path.
- PDF: `pdf-writer`; music glyphs as reusable form objects from the same outlines, so SVG and
  PDF are the same geometry.
- Dependencies stay few and pinned exactly with their licence noted: `ttf-parser`,
  `pdf-writer`, `subsetter` (text font subsets); `resvg` only for test images; the workspace
  crates `ariolos-score` (parser) and `ariolos-lex` (its lexer, for source positions).

## Quality

Rules come from the engraving literature (Gould, Ross, SMuFL defaults) and are judged on
merit: legibility, no collisions, clear spacing proportions, few pages without crowding. Each
constant states its reason where it is defined, or "reason open" where none is known yet.
The engraver does not contain or call LilyPond. About 40 comments in `src/` mark a value,
table or rule as LilyPond's default or as measured on LilyPond's output: among them the staff
and system distances, the prefatory gaps, the page margins, text sizes and paddings, the slur
and tie height curves, and the key-signature and drum-set positions. The line breaker's term
between neighbouring lines and its weight follow LilyPond's line breaker. Known LilyPond
weaknesses the engraver avoids:
- Systems justified independently, so equal notes get different widths on different lines:
  pull every line's force toward the score's median force.
- A wide accidental or dot widens only its own gap: spread the extra space over the run of
  equal durations.
- One global reference duration, so one edit can respace the whole score: fixed duration table.
- Beams: secondary beam ends not quantised, wedges, 3+ beams too close to the head, rests
  colliding with other voices' beams. Slope from the melodic interval, not from x positions,
  so beams do not move when the line is respaced.
- Dynamics and texts on uneven heights ("staircase"): rows with as few height changes as
  possible; texts get horizontal room instead of stacking, the texts of neighbouring notes of
  one bar in one row (`marks::lane_rods`), those on two sides of a bar line too
  (`marks::joint_rods`: the room goes to the end of the first bar), and so do ornaments and
  fermatas (`marks::script_rods`).
- Symmetric slurs floating above leaps: two free end heights fitted to obstacles.
- Group and staff names sharing one column and overlapping: one column per nesting level.
- Weight: line thicknesses from the font's defaults, measured on the output (stroke widths
  and ink coverage per page) rather than assumed.

Aesthetic targets: even grey over the page, flat rather than steep beams, nothing touching that
should not touch and nothing floating away from its note, labels and brackets clearly apart.

Proportions (calibrated on LilyPond 2.26's spacing with Emmentaler; the numbers and their reasons in the code where each constant is defined):
- Density: a fixed duration table, eighth 2.5, quarter 3.3, half 4.4, whole 5.8 sp head to
  head, so an edit never respaces other bars (spacing from each piece's commonest note would);
  the density itself: reason open. The bar line adds about one space to the gap it falls in:
  room for the line, so the notes on either side keep their rhythmic distance. Lines are
  squeezed about as readily as stretched: a slight squeeze keeps a bar on its line instead of
  loosening the lines around it. Compressed, the gap after an augmentation dot gives up white only: the dot and the
  next note's sign are ink, so the gap is not the first to close (a beat where the busiest
  staff rests while another holds a dotted note before a sharp). A dot keeps 0.4 sp before
  the next ink on its staff; only a bar too wide for its line with that white gives it up,
  down to the ink's least distance (0.18 sp), and stays inside its line
  (`spacing::give_way`). Neither rule costs a page but the white before a sign: where breaks
  with fewer lines take fewer pages than the best breaks with both rules, for less than
  `PAGE_COST` a page when both sides are weighed with that white alone, those breaks are
  taken, and their lines that the rules would squeeze past `breaking::TIGHT_FORCE` keep only
  that white while the others keep both rules (`spacing::DotRules`). Such breaks have one or two
  lines fewer than the cheapest with both rules, or, where the rules widen dense bars so much
  that the cheapest breaks with that white alone have fewer lines still, as many as those or
  one or two fewer. The white before a sign stays even where it costs a page: a dot nearer a
  sign reads with it (`G.#A`), which misreads the rhythm; nearer a head or a rest it still
  reads as the dot of the note before. Rules in `tests/close_spacing.rs`, fixtures
  `m4/spacing-dot-before-sign.ly`, `m4/spacing-dot-bar-too-wide.ly`,
  `m4/spacing-dots-page-full.ly`, `m4/spacing-dots-heads-page-full.ly`.
- Vertical: staves 9 sp apart (top line to top line), systems 12, further apart than staves
  so each system reads as one; title block sizes and baselines measured on LilyPond's title
  pages (reasons open), the first system 0.5 sp under its ink. The block draws every
  header field at the place a reader looks for it: dedication, title, subtitle and
  subsubtitle centred; poet left and composer right; meter left and arranger right; piece
  left and opus right, 0.5 sp under the ink above; copyright centred at the foot of page 1,
  which keeps that room free. Left texts stand at the left margin. A left and a right text
  that would come closer than 2 sp take two lines, the right one below. A text wider than the
  line is wrapped at its spaces onto as few lines of its own kind as hold it, as even in
  width as that allows (3 sp from baseline to baseline at the text size, reason open), and a
  word wider than the line alone is set smaller to fit it; LilyPond lets such
  a text run off the page. The endless strip
  has no title block: it is for working, not for print. Rules in `tests/header.rs`, fixtures
  `m4/header-*.ly`. Skylines at 1/8 sp from
  glyph outlines; the marks under a staff and the marks over the next (articulations, dynamics,
  hairpins, texts) also keep the staff padding between their boxes where they stand within
  0.5 sp in x, so an accent never nests into the other staff's accent
  (`m4/staff-distance-marks-between.ly`); fewest pages, squeezing at most 2 sp per gap,
  spreading capped at 6 sp per system gap and 4.5 per staff gap, so systems and staves never
  float apart. A system taller than its page has its staves squeezed to fit: down to the least
  distances their ink allows, at most to the squeezed minimum distances (7 sp inside a group,
  8 otherwise, below the plain 9, a family still a space closer than the gap after it); where
  even that is too tall, until their ink nearly touches (0.2 sp, `system::OVERFULL_PADDING`;
  never into each other's ink), with a warning `layout.overfull` in
  `Engraving::warnings` (`m4/overfull-*.ly`). A lone system that still reaches below the bottom margin after the
  squeeze gets a page longer by exactly that amount (the warning ends
  "the page is made X sp longer to hold it"), never ink below the page; width, staff size,
  positions and breaks stay.
- Pages and last lines (`tests/pages.rs`, fixtures `m4/pages-*.ly`,
  `m4/breaks-lone-last-*.ly`): where a score takes more than one page with its staves where
  they are, a page of several systems may move their staves together to save a page, after
  its gaps between systems are at their least: down to what the ink and the marks of
  neighbouring staves allow, never below the squeezed minimum distances, with no warning, so
  a score takes a page fewer where its staves can come that close without a collision (six
  systems of five staves under a title stand 3 + 3, not 2 + 3 + 1). Each such page is drawn and measured before
  it is kept. The line breaks are the cheapest, or one or two lines fewer where that saves a
  page for less than `PAGE_COST` more, counted as the pages come out, staves moved together
  where that saves a page: a breaking that needs a page less only so is not passed over for
  one that ties with it with the staves where they are (`m4/pages-staves-squeezed.ly` at
  2.6 mm). The pages come first: a page turn more costs the reader more than how the pages
  are set. Among breakings on as many pages one sum decides, each term counting in every
  case: the lines' cost; each page whose staves move together, by the square of the share of
  their room they give (next to nothing for a slight move, a page at their least distances,
  where the marks between them crowd); and how uneven the pages are, the title page included:
  the loosest against the tightest, each by the room its distances between staves have beyond
  their plain lengths per distance (the white at the foot of a page before the last counts as
  spread; a squeeze six times, as it goes three times as far toward its limit and crowds where
  a spread only loosens), by the fourth power of the difference (7 sp a distance cost a page,
  so pages that differ a little cost next to nothing), at most three pages (what a line
  squeezed by three quarters of its white space costs, which reads worse than uneven pages:
  `m4/pages-title-page-shared.ly` at 2.0 mm). So staves move together where that saves a page
  or costs less than the lines it spares (`m4/pages-staves-moved-little.ly`,
  `m4/pages-staves-squeezed.ly` at 1.94 to 2.64 mm), and lines are squeezed past
  `breaking::TIGHT_FORCE` to keep a page, the title page and the only page too, from standing
  crowded beside plain or loose ones (4 + 4 + 4, not 4 + 5 + 4: `m4/pages-crowded-among-loose.ly`;
  3 + 3, not 3 + 4: `m4/pages-moved-beside-plain.ly`; four lines, not five at the least
  distances: `m4/pages-fewer-lines-nested.ly` at 2.6 mm).
  Fewer lines are tried wherever systems of the mean height or the drawn systems
  without their tallest, with their staves where they are or moved together, could need
  fewer pages (systems whose notes nest beside those of the system above need less room than
  their boxes, `m4/pages-fewer-lines-nested.ly`). Of the breakings
  with the fewest pages, the cheapest wins: a page before the last pays for its white, spread
  or left at its foot, whether it holds one system or several, and a last page of one system
  pays a little (`pages::LONE_SYSTEM`). So a last page keeps one short system where the
  pages before would otherwise be spread out or left to one system (2 + 3 + 1, not 2 + 2 + 2
  with page 2 spread; 2 | 1, not a title page of one spread system);
  where small systems let a page before give one away with little spreading, it does. A
  ragged last line of one short bar costs up to as much as a page
  (`breaking::LONE_SPARSE_WEIGHT`, `breaking::LONE_MOST`): the lines above share their bars
  with it, stretched, or take it in squeezed by about half their white space at most (nine
  bars of two fifths of a line: 3 + 3 + 3, the first line squeezed by 54 %, not
  2 + 3 + 3 + 1); it stays where every such breaking costs more (lines much looser than the
  rest, or squeezed further) and none saves a page.
- Line ends: a line gives the tempo marks, rehearsal marks and section labels, and the rows of
  dynamics and texts, that would run past its end room in its last bar (`breaking::line_tail`,
  `marks::line_end_reach`; their ink plus 0.5 sp ends by the staff lines), so nothing runs
  into the margin; the room counts in the line's width, so breaks and pages may move. The rows count
  the words of `cresc.` and `dim.` starting there, and the marks of whole-bar rests (a text
  over the centred rest moves by half of what its bar grows); no item of a row moves right into
  that room to keep its row (it takes another row). The room never makes a line wider than it
  is. A tempo mark, section label or text wider than the line from its place wraps between
  words, its lines about even (`marks::wrap_marks`, `text::even_lines`). A bar wider than its
  line only because its texts want one row gives that row up (`spacing::give_way`): the texts
  take the rows they need, inside the line. Mid-line marks take no room. A mark never moves left of its anchor: a tempo
  starts at its bar's first moment (the printed time signature, else the top staff's head or
  rest there, else that moment's column), never at a later head of the bar; at a printed time
  signature its room counts from the body start less the signature and the white after it.
- Notes on the other staff of a piano (`\change Staff`, `ir::Event::staff`): head, accidental,
  rest and clef are those of the staff that shows the note (`Piece::staff_of`); dynamics and
  hairpins stay in the row of the hand's own staff, texts, articulations and breath marks stand
  with the note. A visitor and the music it meets stem apart (`notation::visit_sides`). A beam
  over both staves runs between them, the upper notes stem down and the lower ones up
  (`beams::knee`), unless a second voice there needs one side (`notation::cross_beam`).
  Fingerings of a visiting note stand on the side of its hand. Where its stem runs to a beam on
  the other staff, fingerings and articulations keep to the side of the head, unless another
  voice has a note there. Neighbouring stems of such a beam keep 2 sp apart
  (`beams::knee_rods`). Beams, stems, slurs and glissandi over both staves are shaped with
  the staves at their least distance and follow the final one (`system::Across`); a slur is
  fitted again to it (`slurs::cross`). A bar with such notes shows both staves
  (`visibility::busy`). `tests/cross_staff.rs`, `tests/staff_changes.rs`,
  fixtures `m8/staff-changes-*.ly`.
- Bar edges (`marks::edge_rods`): where bar lines run through the gap
  between staves (piano staff, bracketed group), a dynamic there keeps 0.3 staff spaces from
  the bar lines before and after its bar. The bar gives the room and the dynamic stays centred
  on its note (moved, it would leave its note); no room is added where the bar starts a line. Only the dynamic
  of a whole-bar rest in a bar of whole-bar rests moves right instead. A hairpin from a bar's
  last event to the next bar's first dynamic gets room for its least length (1.5) before that
  dynamic, so the three stay on one row. A swell (`\< ... \> ... \!`, with or without `\!`
  at the joint) sits on one row with a gap of 0.6 at the joint. Short spacers under a held
  note have no column: the bar gives their hairpins their least length and gaps, and the
  spacers move within that room (`marks::spacer_rods`), so such a swell keeps its row and its
  bar, at a bar's or a line's end too, and a dynamic on a spacer that ends it keeps the row
  (`m4/hairpin-swell-spacers.ly`, `m4/hairpin-swell-spacers-ends.ly`). A hairpin on such a
  spacer starts 0.6 after the dynamic before it in its stream (on the held note, on the
  spacer of the bar's first moment or on a spacer of its own), and on a spacer at the
  dynamic's own moment it starts after it too, on its row, whichever `<< \\ >>` branch the
  source writes first; the bar gives it its least length after that dynamic. A hairpin that
  ends on a spacer at the moment of another branch's dynamic, where the next starts (`\< f \>`
  beside the held note), ends before that dynamic on its row: dynamics and the hairpins
  between them stand on one line (Gould), which a hairpin a row below the dynamic it continues
  breaks (`marks::prior_dynamic`, `m4/hairpin-after-spacer-dynamic.ly`). A hairpin that stopped
  before another voice's dynamic at its end goes on to the end of its note once that dynamic
  stands on another row, up to 0.6 before anything at its own height (`marks::lengthen`,
  `m4/hairpin-other-row.ly`). A spacer at a column
  takes room for its dynamics and hairpins as a note there does, so such hairpins beside the
  other branch's notes keep their least length and gaps between its dynamics, a quarter apart
  and on squeezed lines too (`marks::lane_rods`, `m4/hairpin-joint-other-branch.ly`).
- Breath marks and caesuras (`\breathe`, `\caesura`; `marks.rs breath_marks`): above the staff
  whatever the voice or stem, the comma standing on the top line, the caesura cutting through
  it and ending in the top space; the sign's right edge 1.0 sp before the next ink on its
  staff, or 1.5 sp before the bar line where it ends its bar, also at a line's end; the bar
  gives that room and 0.4 sp after the ink before it (`marks::breath_rods`), at any force; that
  ink includes the ornaments and fermatas above the note before it, which stand at the sign's
  height. A text, tempo or rehearsal mark above the staff that would come within 1.2 sp of the
  sign beside it stands above it instead, so the comma never reads as its punctuation
  ("Andante ,"). Two voices of one staff with a sign at one moment draw one (a caesura where
  either writes one).
  After a rest it keeps no staff shown (`visibility.rs`). Rules in `tests/breath_tempo.rs`,
  fixtures `m8/breathe*.ly`, `m8/caesura*.ly`.
- Tempo: a text alone (`\tempo "Andante"`) is its words in bold, where a tempo with a number
  prints them; a range reads "♩ = 60 – 70", the en dash set apart by the text font's narrowest
  space (TeX Gyre Schola has no thin space). Two tempo marks in one row keep 1 sp apart; a
  mark nearer than 0.8 sp (more than a word space) to the words of the mark before it, or with
  its own words that near, stands above it, never beside it at its height, where they read as
  one phrase ("Meno mosso a tempo"; `LaneStyle::apart`); two metronome marks may stand nearer,
  each starting with its note. A change inside a bar may stand in a voice of `<< \\ >>`
  (`m8/tempo-in-voices.ly`); streams that write one at one moment write the same, drawn once
  (`m8/tempo-text-two-streams.ly`). Fixtures `m8/tempo-text*.ly`, `m8/tempo-range*.ly`.
- Bar marks (`\textMark`, `\textEndMark`, `\jump`, `\fine`, `\segnoMark`, `\codaMark`;
  `front.rs bar_marks`, `marks.rs Stage::bar_marks`): read from the first stream's assembly,
  each at the bar line LilyPond gives it (a start mark at the bar line before its measure, an
  end mark at the one after; at a line break an end mark stays on the earlier line, a start
  mark goes to the new one). Texts upright at 1.06 of the text size, `\jump` and "Fine" in
  italics at the text size; a start text left-aligned on its bar line, an end text ending
  with the bar line's ink (at a sign opening a repeat, `.|:` or `:|.|:`, on the middle of its
  thick line, as the repeat count: the dots after it belong to the next bar), a sign centred on
  it; at a line start a mark begins at the staff,
  at a line end it ends with it. `\jump` and `\fine` stand below the bottom staff the system
  shows, under its lyrics and pedal line; the others above the top one. From the staff out,
  above: bar texts (they belong to the music there, as a note's text does), the tempo, the
  segno and coda signs, then rehearsal marks and section labels outermost, as the marks a
  player looks for when finding a place (Gould: tempo above everything but rehearsal marks;
  LilyPond's priorities give the same order). Each mark keeps 0.8 sp from the staff and other
  ink and a text gap (1 sp) from the ink beside it; two texts at one bar line stack, the
  first written nearest the staff. A bar is at least as wide as each text at its end plus the
  text gap (`marks::bar_mark_rods`), so such a text stays inside its bar: never left of the
  staff where the bar starts a line, never over the bar line before it (where a "Fine" may
  stand, which keeps its row). Signs are 0.75 of the glyph, about the height of a boxed
  rehearsal letter; the second segno or coda draws the sign twice, 0.2 sp apart. `\fine` turns
  a single bar line into the final one and on the last bar prints no text; the front turns a
  `\bar "||"` there into the final one too, but the gate refuses that pair (`fine:bar`), as
  LilyPond's explicit bar line would win and the MusicXML follows it. Bar marks
  belong to the system, so they keep no staff shown (no `visibility.rs busy` change). Not
  click-anchored. Rules in `tests/bar_marks.rs`, fixtures `m8/fine*.ly`, `m8/text-mark*.ly`,
  `m8/text-end-mark*.ly`, `m8/jump*.ly`, `m8/segno*.ly`, `m8/coda*.ly`, `m8/bar-marks*.ly`
  (two streams; marks around a volta repeat and its endings).
- Repeats (`voltas.rs`): a lone ending is played on every pass, so it closes with `:|.` and its
  bracket with a hook, numbered "1.2." or "1.–3." (a full stop 0.1 sp from the digits beside it,
  ink to ink, `voltas::STOP_GAP`: Emmentaler's digits carry no side bearing, so set by their
  advances the stop touched them). A repeat played three times or more without
  endings prints its count over the closing sign, "3×" upright at the text size, its right edge
  on the sign's (in `:|.|:` on the middle of the thick line), so it stands over the bar it
  closes and never past a line's end; without it `:|.` reads "twice". It joins
  the texts at that bar line (`marks::repeat_count`), nearest the staff as it qualifies the
  sign, with tempo and rehearsal marks above it, and its bar keeps room for it. A repeat
  with endings in the repeated music of another stands a row lower wherever the two meet: the
  rows are placed deepest first and each clears the brackets and counts placed before it by
  the bracket's padding, so an outer hook never runs into an inner line (LilyPond keeps one row,
  where "2." and the next "1." read as four endings of one repeat). One inside an ending is
  refused by the gate (`alternative:nested`), as are two repeats that would share a start or
  closing sign (`repeat:shared`: a bar line holds one of each, and the playback and the
  MusicXML read one sign as one repeat). Tempo and marks over an ending stay under its
  bracket. The front reads counts 2 to 999, as the gate. Rules in `tests/repeats.rs`,
  fixtures `m8/repeat-*.ly`.
- Scripts (`marks::script_def`): every script name the front reads has its glyphs above and
  below, where it may stand, its home side and its stacking rank; LilyPond's ornaments with a
  hook or a line (`\prallup` … `\prallmordent`), the Haydn and slashed turns and the
  tremblement (`\prallprall`) are SMuFL's glyphs of the same picture at the ornament rank, the
  very short and the Henze fermatas at the fermata rank, also over whole-bar rests; `\varcoda`
  is the square coda, `\open` and `\halfopen` the brass mutes. Emmentaler draws every script
  from its own glyphs, `\stopped`, the bowings, `\flageolet`, `\thumb`, `\snappizzicato`, the
  wedge and the short, long and very long fermatas included, `\espressivo` at 0.75 of its size
  (`fonts/emmentaler/README.md`). A name without a row is refused by the front and
  the gate. Ornaments and fermatas of neighbouring notes stand in one row, 0.5 sp apart and 0.3
  sp clear of the bar lines: the bar gives them that room (`marks::script_rods`), so a run of
  wide ornaments never climbs. Rules in `tests/scripts_text.rs`, fixtures `m8/scripts-*.ly`.
- Dynamics without a glyph of their own (`\sp`, `\spp`, `\sff`): letter by letter, each pair
  set as the font sets it (Emmentaler's kerning, LilyPond's own: `s` `p` 0.348 apart; in
  Bravura as its two-letter glyph sets the pair: `f` `f` 0.476 closer than their advances), so
  no letter touches the next and no pair stands looser than in the font's own dynamics
  (`m8/dynamics-letters.ly`). Two dynamics on one note stand side by side, 0.4 sp apart ink to
  ink (`m8/two-dynamics.ly`).
- Styled text (`\markup { \bold "Solo" \italic "dolce" }`): one text item per run on one
  baseline, each in its face (regular, italic, bold, bold italic), a word space apart, all with
  the mark's address; the lanes and the spacing measure the whole (`marks::runs_width`). A text
  that begins in italics is expression text and joins the dynamics' row on their side.
  Fixtures `m8/text-*.ly`, `m8/markup-*.ly`.
- Beaming by Gould's conventions wherever a group starts (4/4 eighths by half bar, 2/4 and 3/4
  by bar, compound meters by dotted beat, sixteenths by beat, 7/8 as 2+2+3).
- Prefatory gaps (narrow, so the header reads as one group), the ties' height curve (growing
  with length and levelling off, so long ties do not tower), arpeggio length and padding,
  tremolo strokes near the stem end, brace sizes: measured on LilyPond's pages, the values'
  reasons open. The strokes of a stemless note stand
  on the side its stem would take (middle line: below; `m4/tremolo-stemless-side.ly`).
Kept where they are better than LilyPond: narrower accidental stacks, beam quants without
wedges, tie ends and middles off the staff lines (a long tie arches over a line instead of
lying on it), even forces across lines and runs of equal notes, a short last
line left ragged (but not one short bar alone), lines squeezed by about 30 % of their white
space at most (`breaking::TIGHT_FORCE`), by about half only to save a page or to keep one
short bar from standing alone on the last line (`PAGE_COST`, `breaking::LONE_MOST`), further
only to keep a page from standing crowded among loose ones and never past what three pages
cost (`UNEVEN_MOST`), room for a
hairpin between its dynamics (LilyPond squeezes `ff > p` over two half notes to a dot); heads
of one moment on one line with different alterations each print their sign (grace notes of
the voices standing in one grace column too; a head tied into the moment beside a struck one
as well, and two tied heads where they start a line), and the next head there prints one; a
tie ends before the signs it would cross at its end head, with room kept for it; signs of one
position stand in the order of their heads, every sign printed (when no stack keeps that order,
a sign moves left of the one for the head to its right); crossed voices whose ties
sound together, a head of the upper voice up to a fifth below one of the lower voice's, tie like
one chord: the lower heads' ties curve down, the upper heads' up, and so do the ties beyond them
in their chords, chains, and halves at line ends and starts, so no two ties cross or lie on each
other and none runs through the other voice's head (`ties::uncross`, `ties::CROSSED_MAX`,
`m4/tie-crossed-*.ly`, `m4/tie-chain-crossed-voices.ly`; LilyPond draws them through each other);
where only one of two crossed voices ties, its tie curves away from
the other voice's untied head beside it at its start or end, up to a fifth away, the upper
head's above and the lower head's below, and a chord tied on every head turns all its ties,
which then run between its heads as a chord's ties do; a tie of crossed voices starts after,
or ends before, the other voice's stem beside its head, so it crosses no ink there, with room
for its least length inside a bar (`ties::stem_beside`, `m4/tie-crossed-one-voice.ly`), but
only where it stays attached, keeping its least length after the stem (`ties::keeps_stem_move`).
A tie must read as a tie, and its ends at its heads do that: the half of a tie broken at a
line end or start has only one head, so it moves only past a stem right at its end, after its
own head or dot (less than a head's width, `ties::HALF_STEM_MOVE`); moved past the other
voice's head as well it would touch no head of its own and read as that note's, so there it
keeps its path from its head and crosses the stem (`m4/tie-crossed-line-end.ly`); so does a
tie whose side is written so that the other note's tie curves towards it, where moved past the
stems the two would lie on each other (`ties::keeps_path`); the
stem of a later note under a long tie
stays crossed: bending the tie around it would read worse, and moving the tie off its heads
would detach it; a tie that runs
between the heads of its chord starts after, or ends before, another voice's head beside it
at its height, starts after that head's dot (every tie starts after another voice's dot in its way, `ties::dots_beside`) and ends before a sign there (of the other
voice's chord, or of another head of its own), so it touches no other ink, with room for its
least length; that room counts from where it starts, after its own chord's dots too, so it
never shrinks to a stub that reads as a dot (`ties::heads_beside`, `ties::rods`,
`m4/tie-crossed-chords.ly`, `m4/tie-crossed-dots-signs.ly`, `m4/tie-dotted-chord-sign.ly`);
crossed voices share a column only
where no head, stem or flag meets the other chord, and where the upper voice's chord moves
right of the lower voice's its signs stand left of both chords, never between two heads of one
moment (a dot of the lower chord alone keeps its place beside its head); fermatas on whole-bar rests follow their voice (voice 2's below, Gould;
LilyPond puts both above); equal dynamics and hairpins of one moment and side drawn once
(LilyPond prints `mf mf` or two stacked hairpins), the dynamics of different moments always all;
hairpins and `cresc.` never ended kept to their own bar with a warning (LilyPond drops them and
the dynamic on their note); a hairpin that its note's text leaves too little room starts at the
note and the text goes to the row below, so the hairpin keeps its note and its length, never
over the end dynamic;
a slur end beside an accidental moves out over it by at most 0.9 (`slurs::END_LIFT_MAX`), so a
slur over a leap onto a sign still runs from its first note to its last; climbing past such a
sign it keeps 0.2 from the sign's side too, its start stepping back by at most 0.4 from a sign
right beside it (`slurs::CORNER_REACH`, `slurs::SIGN_ASIDE`); a slur end on a note a
tie ends on or starts from keeps 0.55 between the two ends' centres (`slurs::TIE_END_GAP`) and
clears a staff line only outward, away from the tie, and on a note tied on both sides it
stands outside both ties; so does the open end of a slur broken at a line end beside the open
end of a tie broken with it (`m2/curves-slur-tie-breaks.ly`); an accent or fingering on the
first or last note of a slur that leaves it steeply keeps its place at the note and the slur's
end stands beyond it, also at the note of a piece broken at a line end
(`slurs::MARK_PUSH`: where the slur would push the mark more than 1.9 sp, measured on the
slur's outline as the marks see it; `m2/curves-slur-marks-breaks.ly`), and so does a fermata or
an ornament, which otherwise stands outside every slur, where the slur would push it more than
3 sp (`slurs::ORNAMENT_PUSH`, `m4/fermata-slur-leap.ly`). A mark that the next note's sign
beside it would push over the sign steps aside by at most 0.25 sp instead and keeps its height
(`marks::step_aside`, `m4/accent-beside-next-sign.ly`).
Rules in `tests/curves.rs`: the curve fixtures, every construct fixture and generated
constructs (slurs over steps and leaps, onto signs, from and onto tied notes; both fonts,
loose and tight).

Written ties follow the side marked on a single head or on a whole chord. Facing ties
between nearby chord tones share the space between their heads. A let-ring mark starts
after the dots, and a repeat tie ends before the accidental. Where a repeat tie meets a
sounding tie, both remain legible and retain their own source tokens. See
`tests/written_ties.rs` for both fonts, system breaks and bar-line clearance.

Ordinary slurs and phrasing slurs `\( … \)` pair independently, including at shared
start/end notes and across system breaks. `^(` / `_(` and `^\(` / `_\(` set the opening
side; all pieces of a broken curve retain it. Within one voice, phrasing curves draw outside ordinary curves,
with 0.25 sp of white and a natural-height ratio of 0.333 (ordinary: 0.25); thickness and
height limit are shared. Their source address is their own opening mark, and they do not
hold lyric syllables. Combining compares both the spanner kind and its written side.
Marked spacers open and close written spans at their rhythmic position; a closed span of only
spacers stays invisible. Forced inward curves in polyphony try flatter shapes between the
voices, checked against foreign ink and each other, while retaining their own note attachments.
`tests/phrasing_slurs.rs` checks pairing, both-font outlines, breaks, source targets, spacers,
polyphonic clearance and unisons.

Octave brackets persist per staff and restart at every written setting, even at the same
level. The first and last pitched note bound their span; a state with no notes draws nothing.
Each system repeats the bold italic number, with a hook only at the final note. Brackets
clear notes, curves and articulations; dynamics/texts clear the brackets in turn. Every
number, dash and hook shares its setting's `m:<bar>/ottava@<staff>[.<change>]` click target,
including continued systems. `tests/ottava.rs` checks spans, hooks, source targets, spacing
and both-font collision clearance.

Manual beams: `[ … ]` joins eighths or shorter notes/chords in one bar and voice branch,
without splitting at meter or tuplet boundaries. Notes outside the brackets retain automatic
beaming; `\noBeam` excludes its event. `\autoBeamOff` and `\autoBeamOn` persist per voice,
from the assembly or the top level of a bar. Manual brackets still work while automatic
beaming is off. Grace blocks have independent groups and retain their automatic beaming.
A manual group opened under `\autoBeamOff` continues the first syllable through its closing
note; changing the setting inside the group does not change that decision. Part combining
keeps differing beam instructions separate. `tests/manual_beams.rs` checks members, secondary
beams, source targets, voice state, grace groups and direct-front refusals.

Grace notes: `\slashedGrace { … }` uses the acciaccatura's small notes and slash without
its implicit slur. A flagged single note has its flag crossed; a beamed group has one slash
through its first stem, between heads and beams. Written slurs remain independent. The grace
notes take no measure time and retain their note source targets, including when they begin
a tuplet. `tests/slashed_grace.rs` checks both fonts, upward and downward stems, chords,
page and strip views, and source anchors; fixtures `m8/slashed-grace*.ly`.
Each written grace block has its own beams, even beside another block at the same onset;
plain grace notes cannot swallow a following slashed block's first stem and slash.
The implicit slur of `\acciaccatura` or `\appoggiatura` ends on the first event after its
written block, including a following grace note. Explicit group spans preserve adjacent
commands of the same kind; part combining compares these boundaries before declaring unison.

Lyrics: `\set stanza = "1."` (also `Lyrics.stanza`) labels the next nonempty syllable;
skips and empty text do not consume the label, a second setter replaces it, and a label with
no following syllable is refused. The label is bold at lyric size, on the syllable's baseline,
1 sp before it. Edge rods keep it inside the measure body, after clef, key and time at system
starts, so it never competes with the instrument name; the bar before it keeps only a word
gap from its last word to the label, not the label's room again. A `~` inside quoted or unquoted text
joins words on one note: text runs and an elision sign at the baseline, using each music
font's own glyph. A disjoint pair around one character other than a period is short; the
short signs keep a one-letter word readable. Each sign gets its own width plus the word gap.
Leading, trailing and empty elisions are refused. Spaces inside a syllable keep the same
0.45 sp word gap as separate sung words, preserving kerning inside each word.
`tests/lyrics_text.rs` checks both fonts, system starts, anchors, hyphens and extenders.

## Checks

Most of the engraving is checked by code, on the scene dump (every element with role, box,
staff position, element id):
- Correctness: every note appears once at the right staff position with the right head, stem,
  dots and accidental; measures complete; clef, key and time at each line start.
- Invariants: no overlaps between elements that must not touch; dots in spaces; stems attached
  at the anchor; stem lengths and beam slopes within limits; beam ends on legal quants;
  x increases with time; longer durations never get less space; systems fill their width;
  nothing leaves the page (`page.bounds`, texts included); every item has an address
  (`address.missing`).
- LilyPond as a reference, not a target: some tests pin positions measured on LilyPond 2.26's
  output (`tests/clefs.rs`, `tests/clef_graces.rs`).

Fixtures: minimal strict v1 fixtures per engraving decision, in `tests/fixtures/`.
`tests/fixtures/m8/` holds one construct per file: those the strict gate accepts, which
engrave (`tests/breves_tremolos.rs` measures breves and tremolos, `tests/repeats.rs` the repeats:
lone endings, counts, nested endings, marks over endings, `tests/breath_tempo.rs` breath marks, caesuras and the tempo forms,
`tests/scripts_text.rs` scripts, letter dynamics, styled text and the pins of two dynamics on one
note, marks on rests and a text without a side, `tests/bar_marks.rs` texts and signs at bar
lines). The strict corpus test in `crates/ariolos-lyimport/tests/coverage.rs` checks
all `m*/` fixtures. Accepted inputs must yield pages in both fonts. Eleven inputs have
pinned strict refusals.

## Closed lists

The strict gate (`crates/ariolos-lyimport`) is to accept a name only where the Ariolos engraver
reads it, so the engraver exports the tables it reads and the gate's lists are checked against
them, not against copies: `script_names()` and
`dynamic_names()` (what `layout/marks.rs` draws, the front reading no other script or dynamic), `clef_names()`, `mode_names()`,
`layout_names()` (commands skipped as layout only) and `drum_names()` (what `front.rs` reads),
`key_fifths` (the key signature as the front counts it) and `drum_bar_readable` (whether the
front reads a two-voice drum bar), all at the crate root. Each list is built from the table
its lookup reads, so the two cannot differ.

## Known gaps

Edge cases that are drawn wrongly today. Each has a construct file in `tests/fixtures/m4/`
that names it; `tests/later.rs` holds that they engrave. When one is closed: rename its file,
give it a rule test, take its line out.

- `later-long-beat-beside-sixteenths.ly`: a beat of one dotted quarter beside beats of six
  sixteenths gets 0.32 of their width on a natural line, a rest or a note in the other staff
  alike, and looks narrow beside them; on squeezed lines about a third. What share reads
  right: reason open. The fixed duration table sets the proportion; closing it changes the
  spacing model.

## Performance

Measured on release builds (warm, Apple M1, median of three runs):

- An 80-bar score of 12 staves on 18 pages: 111 ms (front 10, notation 5, layout 96) plus
  9 ms SVG. A 96-bar melody: 6.0 ms. A piano score of two staves: 1.3 ms. The layout stage
  takes most of the time.
- The whole reply (`ariolos score engrave --ly`): 0.18 s for that score; 1.3 s for 43 staves
  on 57 pages, 2.7 s with hiding and combining (several cores).
- Every request engraves the whole piece; an edit of one bar re-engraves everything.
- LilyPond for comparison: 0.4 s (3 systems) to 2.7 s (18 pages), whole file every time.

## Build

A member of the root workspace (`Cargo.toml` at the repository root); builds go to the root
`target/`. Run from the repository root:

```bash
cargo test -p ariolos-engrave
cargo clippy --no-deps -p ariolos-engrave --all-targets -- -D warnings
cargo run -p ariolos-engrave --release --example engrave -- in.ly --svg out.svg --pdf out.pdf [--endless]
cargo run -p ariolos-engrave --release --example engrave -- in.ly --png out.png --combine --paper a3 --fit --hide-empty after_first  # the display setting
cargo test -p ariolos-engrave --release --test layout timing -- --ignored --nocapture          # stage timings
```
