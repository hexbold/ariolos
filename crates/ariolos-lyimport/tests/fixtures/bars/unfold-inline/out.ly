\version "2.26.0"
\language "english"

\header {
  title = "Written Out"
  tagline = ##f
}

% the motif twice
melody.1 = { c''8 d''8 e''8 f''8 g''2 }

melody.2 = { c''8 d''8 e''8 f''8 g''2 }

melody.3 = { c'''1 }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \melody.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
