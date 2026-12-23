\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

% above bar 1
mel.1 = { c''2 % the c is the root
  e''2 }
mel.2 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.1 | \mel.2 | \mel.1 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
