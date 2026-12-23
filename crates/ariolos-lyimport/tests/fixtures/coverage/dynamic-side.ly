% expect: music.side
% what: \p
\version "2.26.0"
\language "english"

\header { title = "dynamic-side" tagline = ##f }

% A dynamic with a forced side.

mel.1 = { c''1^\p }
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
