% expect: asm.shape
\version "2.26.0"
\language "english"

\header { title = "repeat-empty" tagline = ##f }

% A repeat without bars.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { } \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
