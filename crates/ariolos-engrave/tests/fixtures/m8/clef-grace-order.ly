\version "2.26.0"
\language "english"
\header { title = "Clef changes among grace notes" tagline = ##f }
mel.1 = { c'4 \grace { c'16 } \clef bass c'4 c'2 }
mel.2 = { c'4 \clef bass \grace { c'16 } c'4 c'2 }
mel.3 = { c'4 \grace { c'16 } \clef bass \grace { c'16 } c'4 c'2 }
mel.4 = { cs'4 \grace { cs'16 } \clef bass \grace { cs'16 } cs'4 c'2 }
mel.5 = { c'4 \grace { c'16 } \clef bass \grace { c'16 } \clef treble c'4 c'2 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \clef treble \mel.2 | \clef treble \mel.3 | \clef treble \mel.4 | \clef treble \mel.5 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
