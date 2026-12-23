\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% rising eighths
melody.1 = { c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8 }

% falling eighths
melody.2 = { d'''8 c'''8 b''8 a''8 g''8 f''8 e''8 d''8 }

% home
melody.3 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \melody.3 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
