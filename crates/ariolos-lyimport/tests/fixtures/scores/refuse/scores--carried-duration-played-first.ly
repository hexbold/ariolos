\version "2.24.0"
\language "english"
\header { title = "Dur pair" tagline = ##f }
\score { \new Staff \with { midiInstrument = "flute" } { \clef treble \key c \major \time 4/4 c' d' e' f' | g'2 a'2 | } \midi { } }
\score { \new Staff \with { midiInstrument = "flute" } { \clef treble \key c \major \time 4/4 c' d' e' f' | g'2 a'2 | } \layout { } }
