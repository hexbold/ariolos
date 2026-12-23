\version "2.26.0"
\language "english"

\header { title = "Combine Apart" tagline = ##f }

% Two clarinets that never meet: thirds in one rhythm, different rhythms, a beamed group against a rest, an open fifth; always two voices, no labels.

cla.1 = { e''4 f''4 g''4 a''4 }
clb.1 = { c''4 d''4 e''4 f''4 }

cla.2 = { g''2. f''4 }
clb.2 = { e''4 d''4 c''2 }

cla.3 = { e''8 d''8 c''8 d''8 e''2 }
clb.3 = { c''4 r4 c''2 }

cla.4 = { d''1 }
clb.4 = { g'1 }

clarinetOne = {
  \clef treble \key c \major \time 4/4
  \cla.1 | \cla.2 | \cla.3 | \cla.4 | \bar "|."
}
clarinetTwo = {
  \clef treble \key c \major \time 4/4
  \clb.1 | \clb.2 | \clb.3 | \clb.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Clarinet 1" shortInstrumentName = "Cl. 1" midiInstrument = "clarinet" } \clarinetOne
    \new Staff \with { instrumentName = "Clarinet 2" shortInstrumentName = "Cl. 2" midiInstrument = "clarinet" } \clarinetTwo
  >>
  \layout {}
  \midi {}
}
