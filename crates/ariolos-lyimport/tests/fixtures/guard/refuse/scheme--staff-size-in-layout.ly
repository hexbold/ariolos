\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c'1 }
melody = { \clef treble \key c \major \time 4/4 \mel.1 | }
\layout { #(set-global-staff-size 18) }
\score { \new Staff \with { midiInstrument = "flute" } \melody \layout {} \midi {} }
