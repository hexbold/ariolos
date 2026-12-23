\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''4(\startTrillSpan\p d'''4->\< e'''4) f''4\stopTrillSpan\f }
words = \lyricmode { one two }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { << \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "singer" \mel >> \new Lyrics \lyricsto "singer" \words >> \layout {} \midi {} }
