% expect: drummode
% what: tt
\version "2.26.0"
\language "english"

\header { title = "drum-tt" tagline = ##f }

% A LilyPond drum the Ariolos engraver has no place for.

dr.1 = \drummode { bd4 tt4 bd4 sn4 }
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
