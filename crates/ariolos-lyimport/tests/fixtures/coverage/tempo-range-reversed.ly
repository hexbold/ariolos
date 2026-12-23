% expect: music.unsupported
% what: tempo:reversed
\version "2.26.0"
\language "english"

\header { title = "tempo-range-reversed" tagline = ##f }

% A tempo range with the higher number first.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 70-60
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
