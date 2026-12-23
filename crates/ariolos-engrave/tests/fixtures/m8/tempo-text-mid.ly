\version "2.26.0"
\language "english"

\header { title = "ttextmid" tagline = ##f }

mel.1 = { c''2 \tempo "Più mosso" d''2 }
mel.2 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Andante"
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
