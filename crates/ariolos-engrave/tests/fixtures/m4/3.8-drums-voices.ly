\version "2.26.0"
\language "english"

\header { title = "Drum Voices" tagline = ##f }

% Two drum voices in a bar: hi-hat above, bass and snare below.

dr.1 = \drummode { << { hh8 hh8 hh8 hh8 hh8 hh8 hh8 hh8 } \\ { bd4 sn4 bd4 sn4 } >> }
dr.2 = \drummode { << { hh8 hh8 hho8 hhc8 hh8 hh8 cymc4 } \\ { bd4 sn8 bd8 bd4 sn4 } >> }
dr.3 = \drummode { << { cymr4 cymr4 cymr4 cymr4 } \\ { bd8 bd8 sn4 bd8 r8 sn4 } >> }

drumsPart = {
  \time 4/4
  \dr.1 | \dr.2 | \dr.3 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" shortInstrumentName = "Dr." } \drumsPart
  \layout {}
  \midi {}
}
