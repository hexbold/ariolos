\version "2.26.0"
\language "english"

\header { title = "ttextwide" tagline = ##f }

mel.1 = { c''8 d''8 e''8 f''8 }
mel.2 = { g''8 f''8 e''8 d''8 }
mel.3 = { c''2 }

mel = {
  \clef treble \key c \major \time 2/4 \tempo "Allegro ma non troppo, con brio e molto espressivo"
  \mel.1 | \tempo "Meno mosso" \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
