\version "2.26.0"
\language "english"

\header { title = "Grand staff" tagline = ##f }

% A grand staff: two staves of one instrument, joined by a brace, named once.
up.1 = { c''4 e''4 g''4 c'''4 }
low.1 = { c2 g,2 }
up.2 = { b''1 }
low.2 = { g,1 }

upPart = { \clef treble \key c \major \time 4/4 \up.1 | \up.2 | \bar "|." }
lowPart = { \clef bass \key c \major \time 4/4 \low.1 | \low.2 | \bar "|." }

\score {
  \new GrandStaff \with { instrumentName = "Harp" shortInstrumentName = "Hp." midiInstrument = "orchestral harp" } <<
    \new Staff \upPart
    \new Staff \lowPart
  >>
  \layout {}
  \midi {}
}
