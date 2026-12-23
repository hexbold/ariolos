\version "2.26.0"
\language "english"

\header { title = "Combine Mixed Bar" tagline = ##f }

% Two flutes, one bar holding all three states: the first player alone (1.), then unison (a2), then two voices for the last beamed beat; one voice again to end.

fla.1 = { R1 }
flb.1 = { R1 }

fla.2 = { c''4 e''4 g''4 a''8 b''8 }
flb.2 = { r4 e''4 g''4 f''8 g''8 }

fla.3 = { c'''1 }
flb.3 = { c'''1 }

fluteOne = {
  \clef treble \key c \major \time 4/4
  \fla.1 | \fla.2 | \fla.3 | \bar "|."
}
fluteTwo = {
  \clef treble \key c \major \time 4/4
  \flb.1 | \flb.2 | \flb.3 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute 1" shortInstrumentName = "Fl. 1" midiInstrument = "flute" } \fluteOne
    \new Staff \with { instrumentName = "Flute 2" shortInstrumentName = "Fl. 2" midiInstrument = "flute" } \fluteTwo
  >>
  \layout {}
  \midi {}
}
