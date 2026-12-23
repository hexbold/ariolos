\version "2.26.0"
\language "english"

\header {
  title = "Contrabass"
  tagline = ##f
}

% A contrabass part with `\transposition c`, a mid-bar clef change and a pitched rest.

cb.1 = { d1\pp }

cb.2 = { b,2( g,2) }

cb.3 = { a,4 b4\rest \clef treble d'4 \clef bass a,4 }

global = { \key d \major \time 4/4 }

contrabass = { \global \cb.1 | \cb.2 | \cb.3 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Contrabass" midiInstrument = "contrabass" } { \clef bass \transposition c \contrabass }
  \layout {}
  \midi {}
}
