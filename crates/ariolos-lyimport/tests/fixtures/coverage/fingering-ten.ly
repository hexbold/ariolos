% expect: music.unsupported
% what: -10
\version "2.26.0"
\language "english"

\header { title = "fingering-ten" tagline = ##f }

% A fingering above 9.

mel.1 = { c''1-10 }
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
