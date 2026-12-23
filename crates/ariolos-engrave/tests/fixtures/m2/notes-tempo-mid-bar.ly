\version "2.26.0"
\language "english"

\header { title = "Tempo Changes Inside Bars" tagline = ##f }

% A tempo change on the third beat, one on an eighth off the beat, one at a bar line.

mel.1 = { c''4 d''4 \tempo 4 = 96 e''4 f''4 }
mel.2 = { g''2 f''8 \tempo "Meno mosso" 4 = 72 e''8 d''4 }
mel.3 = { c''1 }
mel.4 = { b'4 c''4 d''2 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 120
  \mel.1 | \mel.2 | \tempo 4 = 60 \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
