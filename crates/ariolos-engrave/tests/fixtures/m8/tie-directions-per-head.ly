\version "2.26.0"
\language "english"
\header { title = "Written tie directions" tagline = ##f }

mel.1 = { <c'^~ e'_~ g'>2 <c' e' g'>2 }
mel.2 = { <c' e'>2^~ <c' e'>2 }
mel.3 = { c''2_~ c''4 d''4 }
mel.4 = { g'1^~ }
mel.5 = { g'1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \melody \layout {} \midi {} }
