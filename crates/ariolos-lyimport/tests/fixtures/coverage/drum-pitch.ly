% expect: drummode
% what: c
\version "2.26.0"
\language "english"

\header { title = "drum-pitch" tagline = ##f }

% A pitch in a drum bar.

dr.1 = \drummode { bd4 sn4 c4 sn4 }
dr.2 = \drummode { bd1 }

drumsPart = {
  \time 4/4
  \dr.1 | \dr.2 | \bar "|."
}

\score {
  \new DrumStaff \with { instrumentName = "Drums" } \drumsPart
  \layout {}
  \midi {}
}
