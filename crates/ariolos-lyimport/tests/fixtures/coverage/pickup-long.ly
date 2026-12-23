% expect: pickup
\version "2.26.0"
\language "english"

\header { title = "pickup-long" tagline = ##f }

% A pickup longer than its bar.

mel.0 = { c''2. }
mel.1 = { c''2 }

mel = {
  \clef treble \key c \major \time 2/4 \partial 2.
  \mel.0 | \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
