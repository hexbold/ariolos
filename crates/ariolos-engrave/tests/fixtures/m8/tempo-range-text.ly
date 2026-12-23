\version "2.26.0"
\language "english"

\header { title = "trangetext" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { d''2 \tempo 4. = 40-46 e''2 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Andante" 4 = 60-70
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
