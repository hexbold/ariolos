\version "2.26.0"
\language "english"
\header { tagline = ##f }
vn.1 = { <c'' e''>2~ << { c''2 } \\ { e'2 } >> }
vn.2 = { c''1 }
violin = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | }
\score { \new Staff \with { midiInstrument = "violin" } \violin \layout {} \midi {} }
