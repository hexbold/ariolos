# TeX Gyre Schola (text font)

The engraver's text font (titles, tempo marks, expressions, instrument names, lyrics):
TeX Gyre Schola, a Century Schoolbook design by B. Jackowski and J. M. Nowacki for the TeX
users groups, based on URW's Century Schoolbook L. Read by `src/text.rs`.

## What is here

| File | Face |
|---|---|
| `texgyreschola-regular.otf` | Regular |
| `texgyreschola-italic.otf` | Italic |
| `texgyreschola-bold.otf` | Bold |
| `texgyreschola-bolditalic.otf` | Bold Italic |
| `GUST-FONT-LICENSE.txt` | the licence (GUST Font License 1.0) |
| `lppl.txt` | the LaTeX Project Public License 1.3c it refers to |

Version: TeX Gyre Schola **2.005** (name table: "Version 2.005;PS 2.005;hotconv 1.0.49;
makeotf.lib2.0.14853"). The four `.otf` files are byte for byte the ones LilyPond 2.26.0
installs (equal SHA-256).

## Changes (LPPL 1.3c, clause 6 b)

This folder is a **selection of files** from the TeX Gyre Schola package: only the four
OpenType fonts and the licence. The font files themselves are **not modified** (no renaming,
subsetting or re-encoding). Everything else of the package (Type 1 fonts, metrics, TeX
support files, documentation) is left out. Under the LPPL, distributing only part of the Work
counts as a Derived Work; this note is the notice of that change.

Documents the engraver writes (PDF) embed subsets of these fonts; that is ordinary use of a
font in a document, as LilyPond and LaTeX do.

## The complete, unmodified Work (clause 6 d)

The complete TeX Gyre package, including TeX Gyre Schola, is on CTAN:
<https://ctan.org/pkg/tex-gyre> (Schola alone: <https://ctan.org/pkg/tex-gyre-schola>), and
at GUST: <https://www.gust.org.pl/projects/e-foundry/tex-gyre>.

## No support implied (clause 6 c)

The authors of TeX Gyre Schola (B. Jackowski, J. M. Nowacki, GUST) do not support this copy
or the software that uses it. Report problems with this copy to the maintainers of
ariolos-engrave, not to them.

## Licence

GUST Font License 1.0 (`GUST-FONT-LICENSE.txt`): the LaTeX Project Public License 1.3c or
later (`lppl.txt`), plus a request, not a legal requirement, to rename fonts that are
modified. The fonts here are unmodified and keep their names.
