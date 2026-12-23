\version "2.26.0"
\language "english"

\header {
  title = "Bold Mark"
  tagline = ##f
}

% Two bold section names: a string, and bare words.

mel.1 = { c''4 d''4 e''2 }

mel.2 = { g''2 e''2 }

mel.3 = { d''2 c''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mark \markup { \bold "Refrain" } \mel.2 | \mark \markup \bold { 2. Strophe } \mel.3 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
