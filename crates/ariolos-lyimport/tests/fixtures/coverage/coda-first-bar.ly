% expect: bar.placement
% what: mark:edge
\version "2.26.0"
\language "english"

\header { title = "coda-first-bar" tagline = ##f }

% A coda mark before the first bar: at the end of no bar.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \codaMark \default \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
