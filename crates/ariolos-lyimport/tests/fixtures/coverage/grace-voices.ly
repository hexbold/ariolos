% expect: music.unsupported
% what: grace:nested
\version "2.26.0"
\language "english"

\header { title = "grace-voices" tagline = ##f }

% Two voices inside a grace group.

mel.1 = { \grace { << { c''16 } \\ { a'16 } >> } c''1 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
