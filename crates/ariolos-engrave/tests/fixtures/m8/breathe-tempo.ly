\version "2.26.0"
\language "english"

\header { title = "breathe-tempo" tagline = ##f }

mel.1 = { c''2 d''2 \breathe }
mel.2 = { e''2 f''2 }
mel.3 = { g''2 \breathe \tempo "a tempo" a''2 }
mel.4 = { e''1 \caesura }
mel.5 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Andante"
  \mel.1 | \tempo "rit." \mel.2 | \mel.3 | \mel.4 | \mark \default \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
