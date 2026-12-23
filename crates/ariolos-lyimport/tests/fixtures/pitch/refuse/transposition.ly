\version "2.26.0"
\language "english"

\header {
  title = "Piccolo"
  tagline = ##f
}

% An upward instrument transposition is outside the supported pitch normalisation.

picc.1 = { c''4 d''4 e''2 }

piccolo = { \clef treble \key c \major \time 4/4 \picc.1 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Piccolo" midiInstrument = "piccolo" } { \transposition c'' \piccolo }
  \layout {}
  \midi {}
}
