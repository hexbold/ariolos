% expect: music.side
% what: \)
\version "2.26.0"
\language "english"
\header { title = "phrasing-end-side" tagline = ##f }
mel.1 = { c''2\( d''2^\) }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
