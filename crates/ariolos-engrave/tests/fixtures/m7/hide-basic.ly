\version "2.26.0"
\language "english"

\header { title = "Hide Basic" tagline = ##f }

% Four single staves: the flute plays throughout, the oboe only at the start, the clarinet only at the end, the bassoon in half notes.

fl.1 = { c''4 e''4 g''4 e''4 }
ob.1 = { e'2 g'2 }
cl.1 = { R1 }
bn.1 = { c2 g2 }

fl.2 = { f''4 a''4 c'''4 a''4 }
ob.2 = { f'2 a'2 }
cl.2 = { R1 }
bn.2 = { f2 c2 }

fl.3 = { g''4 f''4 e''4 d''4 }
ob.3 = { d'2 g'2 }
cl.3 = { R1 }
bn.3 = { g2 g,2 }

fl.4 = { c''2 g''2 }
ob.4 = { R1 }
cl.4 = { R1 }
bn.4 = { c1 }

fl.5 = { a''4 g''4 f''4 e''4 }
ob.5 = { R1 }
cl.5 = { R1 }
bn.5 = { f2 a2 }

fl.6 = { d''4 e''4 f''4 g''4 }
ob.6 = { R1 }
cl.6 = { R1 }
bn.6 = { g1 }

fl.7 = { c''4 e''4 g''4 e''4 }
ob.7 = { R1 }
cl.7 = { R1 }
bn.7 = { c2 g2 }

fl.8 = { f''4 a''4 c'''4 a''4 }
ob.8 = { R1 }
cl.8 = { R1 }
bn.8 = { f2 c2 }

fl.9 = { g''4 f''4 e''4 d''4 }
ob.9 = { R1 }
cl.9 = { R1 }
bn.9 = { g2 g,2 }

fl.10 = { c''2 g''2 }
ob.10 = { R1 }
cl.10 = { R1 }
bn.10 = { c1 }

fl.11 = { a''4 g''4 f''4 e''4 }
ob.11 = { R1 }
cl.11 = { R1 }
bn.11 = { f2 a2 }

fl.12 = { d''4 e''4 f''4 g''4 }
ob.12 = { R1 }
cl.12 = { R1 }
bn.12 = { g1 }

fl.13 = { c''4 e''4 g''4 e''4 }
ob.13 = { R1 }
cl.13 = { e'2 g'2 }
bn.13 = { c2 g2 }

fl.14 = { f''4 a''4 c'''4 a''4 }
ob.14 = { R1 }
cl.14 = { f'2 a'2 }
bn.14 = { f2 c2 }

fl.15 = { g''4 f''4 e''4 d''4 }
ob.15 = { R1 }
cl.15 = { d'2 g'2 }
bn.15 = { g2 g,2 }

fl.16 = { c''2 g''2 }
ob.16 = { R1 }
cl.16 = { e'1 }
bn.16 = { c1 }

fl.17 = { a''4 g''4 f''4 e''4 }
ob.17 = { R1 }
cl.17 = { c'2 f'2 }
bn.17 = { f2 a2 }

fl.18 = { d''4 e''4 f''4 g''4 }
ob.18 = { R1 }
cl.18 = { b2 d'2 }
bn.18 = { g1 }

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
cl = {
  \clef treble \key c \major \time 4/4
  \cl.1 | \cl.2 | \cl.3 | \cl.4 | \cl.5 | \cl.6 |
  \cl.7 | \cl.8 | \cl.9 | \cl.10 | \cl.11 | \cl.12 |
  \cl.13 | \cl.14 | \cl.15 | \cl.16 | \cl.17 | \cl.18 |
  \bar "|."
}
bn = {
  \clef bass \key c \major \time 4/4
  \bn.1 | \bn.2 | \bn.3 | \bn.4 | \bn.5 | \bn.6 |
  \bn.7 | \bn.8 | \bn.9 | \bn.10 | \bn.11 | \bn.12 |
  \bn.13 | \bn.14 | \bn.15 | \bn.16 | \bn.17 | \bn.18 |
  \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \ob
    \new Staff \with { instrumentName = "Clarinet" shortInstrumentName = "Cl." midiInstrument = "clarinet" } \cl
    \new Staff \with { instrumentName = "Bassoon" shortInstrumentName = "Bsn." midiInstrument = "bassoon" } \bn
  >>
  \layout {}
  \midi {}
}
