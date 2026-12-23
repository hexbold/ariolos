\version "2.26.0"
\language "english"

\header { title = "Note Across the Bar Line" tagline = ##f }

% bars 1-2
mel.1 = { c''2 d''1 e''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
