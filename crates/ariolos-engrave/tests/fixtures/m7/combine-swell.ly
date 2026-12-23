\version "2.26.0"
\language "english"

\header { title = "Combine Swell" tagline = ##f }

% Two oboes in thirds with the same swell: plain (bar 1) and with the first hairpin ended
% explicitly at the joint (bar 2). Combined, the staff shows each hairpin once, the two on one
% row with a small gap at the joint.

oba.1 = { e''4\< f''4 g''4\> f''4\! }
obb.1 = { c''4\< d''4 e''4\> d''4\! }

oba.2 = { e''4\< f''4 g''4\!\> f''4\! }
obb.2 = { c''4\< d''4 e''4\!\> d''4\! }

oba.3 = { e''1 }
obb.3 = { c''1 }

oboeOne = {
  \clef treble \key c \major \time 4/4
  \oba.1 | \oba.2 | \oba.3 | \bar "|."
}
oboeTwo = {
  \clef treble \key c \major \time 4/4
  \obb.1 | \obb.2 | \obb.3 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Oboe 1" shortInstrumentName = "Ob. 1" midiInstrument = "oboe" } \oboeOne
    \new Staff \with { instrumentName = "Oboe 2" shortInstrumentName = "Ob. 2" midiInstrument = "oboe" } \oboeTwo
  >>
  \layout {}
  \midi {}
}
