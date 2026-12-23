\version "2.26.0"
\language "english"
\header { tagline = ##f }
vc.1 = { c1 }
pn.1 = { e'1 }
cello = { \clef bass \key c \major \time 4/4 \vc.1 | }
piano = { \clef treble \key c \major \time 4/4 \pn.1 | }
\book { \bookOutputName "a" \score { << \new Staff \with { midiInstrument = "cello" } \cello \new Staff \with { midiInstrument = "acoustic grand" } \piano >> \layout {} \midi {} } }
\book { \bookOutputName "b" \score { << \new Staff \piano \new Staff \cello >> \layout {} } }
