% expect: repeat.tremolo
\version "2.26.0"
\language "english"

\header { title = "tremolo-inner-colon" tagline = ##f }

% A tremolo part with its own strokes.

mel.1 = { \repeat tremolo 4 { c''16:32 e''16 } d''2 }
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
