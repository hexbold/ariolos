\version "2.24.0"
\language "english"
\header { title = "Lang in score" tagline = ##f }
\score { \new Staff \with { midiInstrument = "flute" } { \clef treble \key c \major \time 4/4 c'4 b'4 \language "deutsch" h'2 | } \layout { } }
\score { \new Staff \with { midiInstrument = "flute" } { \clef treble \key c \major \time 4/4 c'4 b'4 \language "deutsch" h'2 | } \midi { } }
