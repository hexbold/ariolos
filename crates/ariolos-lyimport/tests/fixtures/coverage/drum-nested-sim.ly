% expect: L3.text_only
% what: <<
\version "2.26.0"
\language "english"

\header { title = "drum-nested-sim" tagline = ##f }

% Voices inside a voice of a drum bar.

dr.1 = \drummode { << { hh8 hh8 << { hh8 hh8 } \\ { cymc4 } >> hh4 hh4 } \\ { bd4 sn4 bd4 sn4 } >> }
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
