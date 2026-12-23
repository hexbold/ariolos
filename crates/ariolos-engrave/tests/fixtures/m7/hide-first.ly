\version "2.26.0"
\language "english"

\header { title = "Hide First" tagline = ##f }

% The oboe and the bassoon enter in later systems; the triangle never plays.

fl.1 = { c''4 e''4 g''4 e''4 }
ob.1 = { R1 }
bn.1 = { R1 }
tri.1 = \drummode { R1 }

fl.2 = { f''4 a''4 c'''4 a''4 }
ob.2 = { R1 }
bn.2 = { R1 }
tri.2 = \drummode { R1 }

fl.3 = { g''4 f''4 e''4 d''4 }
ob.3 = { R1 }
bn.3 = { R1 }
tri.3 = \drummode { R1 }

fl.4 = { c''2 g''2 }
ob.4 = { R1 }
bn.4 = { R1 }
tri.4 = \drummode { R1 }

fl.5 = { a''4 g''4 f''4 e''4 }
ob.5 = { R1 }
bn.5 = { R1 }
tri.5 = \drummode { R1 }

fl.6 = { d''4 e''4 f''4 g''4 }
ob.6 = { R1 }
bn.6 = { R1 }
tri.6 = \drummode { R1 }

fl.7 = { c''4 e''4 g''4 e''4 }
ob.7 = { R1 }
bn.7 = { R1 }
tri.7 = \drummode { R1 }

fl.8 = { f''4 a''4 c'''4 a''4 }
ob.8 = { f'2 a'2 }
bn.8 = { R1 }
tri.8 = \drummode { R1 }

fl.9 = { g''4 f''4 e''4 d''4 }
ob.9 = { d'2 g'2 }
bn.9 = { R1 }
tri.9 = \drummode { R1 }

fl.10 = { c''2 g''2 }
ob.10 = { e'1 }
bn.10 = { R1 }
tri.10 = \drummode { R1 }

fl.11 = { a''4 g''4 f''4 e''4 }
ob.11 = { c'2 f'2 }
bn.11 = { R1 }
tri.11 = \drummode { R1 }

fl.12 = { d''4 e''4 f''4 g''4 }
ob.12 = { b2 d'2 }
bn.12 = { R1 }
tri.12 = \drummode { R1 }

fl.13 = { c''4 e''4 g''4 e''4 }
ob.13 = { e'2 g'2 }
bn.13 = { c2 g2 }
tri.13 = \drummode { R1 }

fl.14 = { f''4 a''4 c'''4 a''4 }
ob.14 = { f'2 a'2 }
bn.14 = { f2 c2 }
tri.14 = \drummode { R1 }

fl.15 = { g''4 f''4 e''4 d''4 }
ob.15 = { d'2 g'2 }
bn.15 = { g2 g,2 }
tri.15 = \drummode { R1 }

fl.16 = { c''2 g''2 }
ob.16 = { e'1 }
bn.16 = { c1 }
tri.16 = \drummode { R1 }

fl.17 = { a''4 g''4 f''4 e''4 }
ob.17 = { c'2 f'2 }
bn.17 = { f2 a2 }
tri.17 = \drummode { R1 }

fl.18 = { d''4 e''4 f''4 g''4 }
ob.18 = { b2 d'2 }
bn.18 = { g1 }
tri.18 = \drummode { R1 }

fl = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 |
  \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 |
  \fl.13 | \fl.14 | \fl.15 | \fl.16 | \fl.17 | \fl.18 |
  \bar "|."
}
ob = {
  \clef treble \key c \major \time 4/4
  \ob.1 | \ob.2 | \ob.3 | \ob.4 | \ob.5 | \ob.6 |
  \ob.7 | \ob.8 | \ob.9 | \ob.10 | \ob.11 | \ob.12 |
  \ob.13 | \ob.14 | \ob.15 | \ob.16 | \ob.17 | \ob.18 |
  \bar "|."
}
bn = {
  \clef bass \key c \major \time 4/4
  \bn.1 | \bn.2 | \bn.3 | \bn.4 | \bn.5 | \bn.6 |
  \bn.7 | \bn.8 | \bn.9 | \bn.10 | \bn.11 | \bn.12 |
  \bn.13 | \bn.14 | \bn.15 | \bn.16 | \bn.17 | \bn.18 |
  \bar "|."
}
tri = {
  \time 4/4
  \tri.1 | \tri.2 | \tri.3 | \tri.4 | \tri.5 | \tri.6 |
  \tri.7 | \tri.8 | \tri.9 | \tri.10 | \tri.11 | \tri.12 |
  \tri.13 | \tri.14 | \tri.15 | \tri.16 | \tri.17 | \tri.18 |
  \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \ob
    \new Staff \with { instrumentName = "Bassoon" shortInstrumentName = "Bsn." midiInstrument = "bassoon" } \bn
    \new DrumStaff \with { instrumentName = "Triangle" shortInstrumentName = "Tri." } \tri
  >>
  \layout {}
  \midi {}
}
