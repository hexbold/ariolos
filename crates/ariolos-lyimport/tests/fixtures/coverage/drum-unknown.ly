% expect: drummode
% what: foo
\version "2.26.0"
\language "english"

\header { title = "drum-unknown" tagline = ##f }

% A word that is no drum name.

dr.1 = \drummode { bd4 sn4 foo4 sn4 }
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
