% expect: music.unsupported
% what: coda:third
\version "2.26.0"
\language "english"

\header { title = "coda-default-third" tagline = ##f }

% Three coda marks.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \codaMark \default \mel.2 | \codaMark \default \mel.3 | \codaMark \default \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
