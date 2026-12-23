\version "2.24.0"
\language "english"

\header { title = "A Copy Without Its Duration" tagline = ##f }

% `c` took its duration where it was written: a copy in \relative would take another
motif = { c e4 }

mel = \relative c' { d2 \motif d4 }

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
