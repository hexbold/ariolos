\version "2.26.0"
\language "english"

\header { title = "Hide All Rest" tagline = ##f }

% Two staves that both rest from bar 7 to bar 34: whole systems of rests show every staff.

upper.1 = { c''4 e''4 g''4 e''4 }
lower.1 = { c2 g2 }

upper.2 = { f''4 a''4 c'''4 a''4 }
lower.2 = { f2 c2 }

upper.3 = { g''4 f''4 e''4 d''4 }
lower.3 = { g2 g,2 }

upper.4 = { c''2 g''2 }
lower.4 = { c1 }

upper.5 = { a''4 g''4 f''4 e''4 }
lower.5 = { f2 a2 }

upper.6 = { d''4 e''4 f''4 g''4 }
lower.6 = { g1 }

upper.7 = { R1 }
lower.7 = { R1 }

upper.8 = { R1 }
lower.8 = { R1 }

upper.9 = { R1 }
lower.9 = { R1 }

upper.10 = { R1 }
lower.10 = { R1 }

upper.11 = { R1 }
lower.11 = { R1 }

upper.12 = { R1 }
lower.12 = { R1 }

upper.13 = { R1 }
lower.13 = { R1 }

upper.14 = { R1 }
lower.14 = { R1 }

upper.15 = { R1 }
lower.15 = { R1 }

upper.16 = { R1 }
lower.16 = { R1 }

upper.17 = { R1 }
lower.17 = { R1 }

upper.18 = { R1 }
lower.18 = { R1 }

upper.19 = { R1 }
lower.19 = { R1 }

upper.20 = { R1 }
lower.20 = { R1 }

upper.21 = { R1 }
lower.21 = { R1 }

upper.22 = { R1 }
lower.22 = { R1 }

upper.23 = { R1 }
lower.23 = { R1 }

upper.24 = { R1 }
lower.24 = { R1 }

upper.25 = { R1 }
lower.25 = { R1 }

upper.26 = { R1 }
lower.26 = { R1 }

upper.27 = { R1 }
lower.27 = { R1 }

upper.28 = { R1 }
lower.28 = { R1 }

upper.29 = { R1 }
lower.29 = { R1 }

upper.30 = { R1 }
lower.30 = { R1 }

upper.31 = { R1 }
lower.31 = { R1 }

upper.32 = { R1 }
lower.32 = { R1 }

upper.33 = { R1 }
lower.33 = { R1 }

upper.34 = { R1 }
lower.34 = { R1 }

upper.35 = { a''4 g''4 f''4 e''4 }
lower.35 = { f2 a2 }

upper.36 = { d''4 e''4 f''4 g''4 }
lower.36 = { g1 }

upper.37 = { c''4 e''4 g''4 e''4 }
lower.37 = { c2 g2 }

upper.38 = { f''4 a''4 c'''4 a''4 }
lower.38 = { f2 c2 }

upper.39 = { g''4 f''4 e''4 d''4 }
lower.39 = { g2 g,2 }

upper.40 = { c''2 g''2 }
lower.40 = { c1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 |
  \upper.7 | \upper.8 | \upper.9 | \upper.10 | \upper.11 | \upper.12 |
  \upper.13 | \upper.14 | \upper.15 | \upper.16 | \upper.17 | \upper.18 |
  \upper.19 | \upper.20 | \upper.21 | \upper.22 | \upper.23 | \upper.24 |
  \upper.25 | \upper.26 | \upper.27 | \upper.28 | \upper.29 | \upper.30 |
  \upper.31 | \upper.32 | \upper.33 | \upper.34 | \upper.35 | \upper.36 |
  \upper.37 | \upper.38 | \upper.39 | \upper.40 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 |
  \lower.7 | \lower.8 | \lower.9 | \lower.10 | \lower.11 | \lower.12 |
  \lower.13 | \lower.14 | \lower.15 | \lower.16 | \lower.17 | \lower.18 |
  \lower.19 | \lower.20 | \lower.21 | \lower.22 | \lower.23 | \lower.24 |
  \lower.25 | \lower.26 | \lower.27 | \lower.28 | \lower.29 | \lower.30 |
  \lower.31 | \lower.32 | \lower.33 | \lower.34 | \lower.35 | \lower.36 |
  \lower.37 | \lower.38 | \lower.39 | \lower.40 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Violin" shortInstrumentName = "Vln." midiInstrument = "violin" } \upper
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \lower
  >>
  \layout {}
  \midi {}
}
