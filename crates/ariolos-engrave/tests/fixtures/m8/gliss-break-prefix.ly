\version "2.26.0"
\language "english"
\header { title = "Glissando beside a clef change" tagline = ##f }
mel.1 = { c'''1\glissando }
mel.2 = { cs,1 }
mel = { \clef treble \key d \major \time 4/4 \mel.1 | \clef bass \mel.2 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
