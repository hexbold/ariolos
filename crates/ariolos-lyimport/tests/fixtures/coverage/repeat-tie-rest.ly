% expect: music.unattached
% what: half-tie:rest
\version "2.26.0"
\language "english"
\header { title = "repeat-tie-rest" tagline = ##f }
mel.1 = { r1\repeatTie }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
