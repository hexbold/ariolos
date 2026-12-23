% expect: repeat.alternative
\version "2.26.0"
\language "english"

\header { title = "repeat-alt-empty-body" tagline = ##f }

% Endings after an empty repeat body.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { } \alternative { { \mel.1 | } { \mel.2 | } } \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
