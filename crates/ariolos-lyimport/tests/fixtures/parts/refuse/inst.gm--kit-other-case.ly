\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }
mel.1 = { c''4\p d''4 e''4\f f''4 }
mel.2 = { g''1\mf }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }
\score { \new Staff \with { midiInstrument = "Room Kit" } \mel \layout { } \midi { } }
