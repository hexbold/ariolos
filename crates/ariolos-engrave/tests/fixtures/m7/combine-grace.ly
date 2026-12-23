\version "2.26.0"
\language "english"

\header { title = "Combine Grace Notes" tagline = ##f }

% Two oboes: equal grace notes (a2), grace notes in one player only (two voices), equal appoggiaturas before an equal rest, a2.

oba.1 = { \grace d''8 c''4 e''4 g''2 }
obb.1 = { \grace d''8 c''4 e''4 g''2 }

oba.2 = { \acciaccatura b'8 c''2 \grace { d''16 e''16 } f''2 }
obb.2 = { c''2 f''2 }

oba.3 = { \appoggiatura d''8 c''2 r2 }
obb.3 = { \appoggiatura d''8 c''2 r2 }

oba.4 = { g'1 }
obb.4 = { g'1 }

oboeOne = {
  \clef treble \key c \major \time 4/4
  \oba.1 | \oba.2 | \oba.3 | \oba.4 | \bar "|."
}
oboeTwo = {
  \clef treble \key c \major \time 4/4
  \obb.1 | \obb.2 | \obb.3 | \obb.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Oboe 1" shortInstrumentName = "Ob. 1" midiInstrument = "oboe" } \oboeOne
    \new Staff \with { instrumentName = "Oboe 2" shortInstrumentName = "Ob. 2" midiInstrument = "oboe" } \oboeTwo
  >>
  \layout {}
  \midi {}
}
