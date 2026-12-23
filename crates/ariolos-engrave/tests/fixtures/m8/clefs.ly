\version "2.26.0"
\language "english"

\header { title = "clefs" tagline = ##f }

mel.1 = { c'1 }
mel.2 = { c'1 }
mel.3 = { c'1 }
mel.4 = { c'1 }
mel.5 = { c'1 }
mel.6 = { c'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \clef bass \mel.2 | \clef alto \mel.3 | \clef tenor \mel.4 | \clef "treble_8" \mel.5 | \clef "bass_8" \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
