\version "2.26.0"
\language "english"
\header { title = "C" tagline = ##f }
\score { \new Staff \with { midiInstrument = "flute" } { \clef treble \key c \major \time 4/4 c''2 d''2 \caesura ^\fermata | e''1 | } \layout { } \midi { } }
