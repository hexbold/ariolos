\version "2.24.0"
\language "english"
\header { title = "D" tagline = ##f }
a = { c'2 d'2 }
b = { e' f' }
\score { \new Staff \with { midiInstrument = "flute" } { \clef treble \key c \major \time 4/4 \a \b } \layout { } \midi { } }
