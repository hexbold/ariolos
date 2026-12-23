\version "2.26.0"
\language "english"

\header { title = "ttextchange" tagline = ##f }

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''1 }
mel.3 = { f''4 e''4 d''4 c''4 }
mel.4 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 120
  \mel.1 | \mel.2 | \tempo "Meno mosso" \mel.3 | \tempo "a tempo" \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
