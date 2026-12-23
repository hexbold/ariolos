\version "2.24.0"
\language "deutsch"
\header { title = "Rel lang" tagline = ##f }
m = { es4 as b c }
\language "english"
\score { \new Staff \with { midiInstrument = "flute" } \relative c' { \m } \layout { } \midi { } }
