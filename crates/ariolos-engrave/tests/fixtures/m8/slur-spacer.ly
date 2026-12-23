\version "2.26.0"
\language "english"
\header { title = "Slurs with invisible attachments" tagline = ##f }
mel.1 = { c''2( s2) }
mel.2 = { s2\( d''2\) }
mel.3 = { c''4\( d''4 s4\) r4 }
mel.4 = { s4\( r4 c''4 d''4\) }
mel.5 = { s2\( s2\) }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
