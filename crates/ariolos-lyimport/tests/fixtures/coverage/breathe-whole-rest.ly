% expect: music.unattached
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-whole-rest" tagline = ##f }

% A breath mark after a whole-bar rest R.

mel.1 = { R1 \breathe }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
