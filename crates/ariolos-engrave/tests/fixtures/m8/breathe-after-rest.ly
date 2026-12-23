\version "2.26.0"
\language "english"

\header { title = "breatherest" tagline = ##f }

mel.1 = { c''4 r4 \breathe c''2 }
mel.2 = { c''2 r2 \breathe }
mel.3 = { r4 \caesura a'4 r8 \breathe a'8 a'4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
