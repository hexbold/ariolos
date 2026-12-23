\version "2.24.0"
\language "english"
\header { title = "Redef" tagline = ##f }
m = { c4 d e f }
\score { \new Staff \with { midiInstrument = "flute" } \relative c' { \m } \layout { } }
m = { g4 a b c }
\score { \new Staff \with { midiInstrument = "flute" } \relative c' { \m } \midi { } }
