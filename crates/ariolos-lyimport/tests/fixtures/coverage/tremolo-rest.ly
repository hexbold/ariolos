% expect: repeat.tremolo
\version "2.26.0"
\language "english"

\header { title = "tremolo-rest" tagline = ##f }

% A tremolo on a rest.

mel.1 = { \repeat tremolo 4 { r16 e''16 } d''2 }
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
