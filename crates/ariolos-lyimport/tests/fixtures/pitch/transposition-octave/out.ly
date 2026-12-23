\version "2.26.0"
\language "english"

\header {
  title = "Contrabass"
  tagline = ##f
}

% A contrabass part with `\transposition c`, a mid-bar clef change and a pitched rest.

cb.1 = { d,1\pp }

cb.2 = { b,,2( g,,2) }

cb.3 = { a,,4 b,4\rest \clef "treble_8" d4 \clef "bass_8" a,,4 }

contrabass = { \clef "bass_8" \key d \major \time 4/4 \cb.1 | \cb.2 | \cb.3 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Contrabass" midiInstrument = "contrabass" } \contrabass
  \layout {}
  \midi {}
}
