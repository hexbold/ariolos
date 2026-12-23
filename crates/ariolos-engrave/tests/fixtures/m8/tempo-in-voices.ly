\version "2.26.0"
\language "english"

\header { title = "tempo-in-voices" tagline = ##f }

mel.1 = { << { c''4 d''4 \tempo "Meno mosso" e''4 f''4 } \\ { a'2 g'2 } >> }
mel.2 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 120
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
