\version "2.26.0"
\language "english"
\header { tagline = ##f }
vn.1 = { g'4 a'4 b'4 c''4 }
vn.2 = { d''1 }
violin = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | }
\score { \new Staff \with { midiInstrument = "violin" } \violin \layout {} }
\score { \new Staff \with { midiInstrument = "violin" } \violin \layout {} }
\score { \new Staff \with { midiInstrument = "violin" } \violin \midi {} }
