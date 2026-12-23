\version "2.26.0"
\language "english"
\header { title = "Accidentals after clef changes" tagline = ##f }
mel.1 = { cs'4 \clef bass cs'4 \clef treble cs'4 c'4 }
mel.2 = { cs'4~ \clef bass cs'4 cs'4 c'4 }
mel.3 = { cs'4 \clef treble \slashedGrace { cs'16 } cs'4 cs'4 c'4 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
