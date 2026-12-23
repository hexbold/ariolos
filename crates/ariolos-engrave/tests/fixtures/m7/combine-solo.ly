\version "2.26.0"
\language "english"

\header { title = "Combine Solo" tagline = ##f }

% Two oboes taking turns: the first alone (1.), the second alone (2.), a bar where both rest, the second again (2. repeated after the whole bar of rest), then the first.

oba.1 = { c''4\p( d''4 e''4 f''4) }
obb.1 = { R1 }

oba.2 = { g''2 e''2 }
obb.2 = { R1 }

oba.3 = { R1 }
obb.3 = { e''4\p( f''4 g''4 a''4) }

oba.4 = { R1 }
obb.4 = { g''1 }

oba.5 = { R1 }
obb.5 = { R1 }

oba.6 = { R1 }
obb.6 = { c''2 d''2 }

oba.7 = { e''1 }
obb.7 = { R1 }

oboeOne = {
  \clef treble \key c \major \time 4/4
  \oba.1 | \oba.2 | \oba.3 | \oba.4 | \oba.5 | \oba.6 | \oba.7 | \bar "|."
}
oboeTwo = {
  \clef treble \key c \major \time 4/4
  \obb.1 | \obb.2 | \obb.3 | \obb.4 | \obb.5 | \obb.6 | \obb.7 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Oboe 1" shortInstrumentName = "Ob. 1" midiInstrument = "oboe" } \oboeOne
    \new Staff \with { instrumentName = "Oboe 2" shortInstrumentName = "Ob. 2" midiInstrument = "oboe" } \oboeTwo
  >>
  \layout {}
  \midi {}
}
