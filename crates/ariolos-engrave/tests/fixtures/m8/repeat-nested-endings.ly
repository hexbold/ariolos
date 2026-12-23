\version "2.26.0"
\language "english"

\header { title = "Nested repeats" tagline = ##f }

% A repeat with two endings inside a repeat that has two endings of its own.
mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }
mel.5 = { g''1 }
mel.6 = { a''1 }
mel.7 = { b''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \repeat volta 2 { \mel.2 | \repeat volta 2 { \mel.3 | } \alternative { { \mel.4 | } { \mel.5 | } } } \alternative { { \mel.6 | } { \mel.7 | } } \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
