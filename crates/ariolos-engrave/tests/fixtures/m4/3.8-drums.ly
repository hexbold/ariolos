\version "2.26.0"
\language "english"

\header { title = "Drums" tagline = ##f }

% A drum staff next to a pitched staff: single drums, drum chords, rests, a whole-bar rest.

bass.1 = { c4 g,4 c4 g,4 }
dr.1 = \drummode { bd4 sn4 bd4 sn4 }
bass.2 = { f,2 g,2 }
dr.2 = \drummode { <bd hh>8 hh8 <sn hh>8 hh8 <bd hh>8 hh8 <sn hh>8 hh8 }
bass.3 = { a,4 e4 a,4 e4 }
dr.3 = \drummode { <bd cymc>4 r4 tomh8 tomh8 tommh8 toml8 }
bass.4 = { f,2 g,2 }
dr.4 = \drummode { R1 }
bass.5 = { c1 }
dr.5 = \drummode { <bd cymc>2 sn4 sn16 sn16 sn8 }

bass = {
  \clef bass \key c \major \time 4/4
  \bass.1 | \bass.2 | \bass.3 | \bass.4 | \bass.5 | \bar "|."
}
drumsPart = {
  \time 4/4
  \dr.1 | \dr.2 | \dr.3 | \dr.4 | \dr.5 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Bass" shortInstrumentName = "Bs." midiInstrument = "electric bass (finger)" } \bass
    \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  >>
  \layout {}
  \midi {}
}
