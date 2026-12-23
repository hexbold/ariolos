\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''2 d''2 }
melody = { \clef treble \key c \major \time 4/4 \mel.1 | }
verse = \lyricmode { \skip 4 la la }
\score { << \new Staff \with { midiInstrument = "voice oohs" } \new Voice = "melody" \melody \new Lyrics \lyricsto "melody" \verse >> \layout {} \midi {} }
