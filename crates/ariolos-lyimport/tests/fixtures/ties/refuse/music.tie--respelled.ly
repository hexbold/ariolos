\version "2.26.0"
\language "english"
\header { tagline = ##f }
vn.1 = { gs'2~ <af' c''>2 }
vn.2 = { <c'' gs''>1~ }
vn.3 = { <c' af''>1 }
violin = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | \vn.3 | }
\score { \new Staff \with { midiInstrument = "violin" } \violin \layout {} \midi {} }
