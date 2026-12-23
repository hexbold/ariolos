% expect: repeat.tremolo
\version "2.26.0"
\language "english"

\header { title = "tremolo-three-notes" tagline = ##f }

% A tremolo of three notes.

mel.1 = { \repeat tremolo 4 { c''16 d''16 e''16 } d''4 }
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
