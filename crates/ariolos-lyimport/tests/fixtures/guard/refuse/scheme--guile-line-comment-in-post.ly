\version "2.26.0"
\language "english"
\header { title = "LC" tagline = ##f }
mel.1 = { c'1\finger #
; x
(begin (display "PWNED-FINGER\n") 3) }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "flute" } \mel \layout { } \midi { } }
