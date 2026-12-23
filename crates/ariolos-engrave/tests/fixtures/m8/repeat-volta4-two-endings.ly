\version "2.26.0"
\language "english"

\header { title = "Four times, two endings" tagline = ##f }

% A repeat played four times with two endings: the first ending is taken three times.
mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 4 { \mel.1 | \mel.2 | } \alternative { { \mel.3 | } { \mel.4 | } } \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
