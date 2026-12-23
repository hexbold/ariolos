% expect: music.unsupported
% what: grace:nested
\version "2.26.0"
\language "english"

\header { title = "grace-nested" tagline = ##f }

% A grace group inside a grace group.

mel.1 = { \grace { c''16 \grace { d''32 } } c''1 }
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
