\version "2.26.0"
\language "english"

\header { title = "Simultaneous Helper" tagline = ##f }

global = { \time 2/4 \key g \major }

mel.1 = { g'4 b'4 }
mel.2 = { d''2 }

mel = {
  \clef treble
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } << \global \mel >>
  \layout {}
  \midi {}
}
