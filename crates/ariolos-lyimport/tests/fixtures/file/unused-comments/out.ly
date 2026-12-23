\version "2.26.0"
\language "english"

\header {
  title = "Unused Comments"
  tagline = ##f
}

% Bar 1: C major, the theme starts
% [alt] the alto holds the third
mel.1 = { c''4 d''4 e''4 f''4 }

% Bar 2: G major, half cadence
% [alt] the alto falls
mel.2 = { g''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
