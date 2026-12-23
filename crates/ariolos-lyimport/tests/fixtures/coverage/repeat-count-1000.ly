% expect: repeat.volta
\version "2.26.0"
\language "english"

\header { title = "repeat-count-1000" tagline = ##f }

% A repeat played 1000 times.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 1000 { \mel.1 | \mel.2 | } \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
