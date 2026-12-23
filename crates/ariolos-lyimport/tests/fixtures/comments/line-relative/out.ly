\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% rising line
melody.1 = { c''4 d''4 e''4 f''4 }

% held
melody.2 = { g''1 }

% falling
melody.3 = { a''4 g''4 f''4 e''4 }

melody.4 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \melody.3 | \melody.4 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
