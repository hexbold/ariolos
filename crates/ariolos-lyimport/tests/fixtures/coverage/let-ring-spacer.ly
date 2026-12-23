% expect: music.unattached
% what: half-tie:rest
\version "2.26.0"
\language "english"
\header { title = "let-ring-spacer" tagline = ##f }
mel.1 = { s1_\laissezVibrer }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
