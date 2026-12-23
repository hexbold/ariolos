\version "2.26.0"
\language "english"

\header {
  title = "Q"
  tagline = ##f
}

% tonic chord
melody.1 = { <c' e' g'>4 <c' e' g'>4 <c' e' g'>4 <c' e' g'>4 }

% still tonic
melody.2 = { <c' e' g'>2 <c' e' g'>2 }

% supertonic
melody.3 = { <d' f' a'>4 <d' f' a'>4 <d' f' a'>4 <d' f' a'>4 }

% held
melody.4 = { <d' f' a'>1 }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \melody.3 | \melody.4 | }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \melody
  \layout {}
  \midi {}
}
