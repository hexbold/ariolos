% expect: music.spanner
% what: \startTrillSpan
\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''2\startTrillSpan d''2\startTrillSpan }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
