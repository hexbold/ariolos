% expect: repeat.tremolo
\version "2.26.0"
\language "english"

\header { title = "tremolo-in-grace" tagline = ##f }

% A tremolo inside a grace group.

mel.1 = { \grace { \repeat tremolo 2 { c''32 e''32 } } c''1 }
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
