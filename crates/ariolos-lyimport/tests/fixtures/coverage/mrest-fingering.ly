% expect: music.unattached
\version "2.26.0"
\language "english"

\header { title = "mrest-fingering" tagline = ##f }

% A fingering on a whole-bar rest.

mel.1 = { R1-3 }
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
