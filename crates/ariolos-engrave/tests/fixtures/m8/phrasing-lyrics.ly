\version "2.26.0"
\language "english"
\header { title = "Phrasing does not hold syllables" tagline = ##f }
mel.1 = { c''4\( d''4 e''4 f''4\) }

verseWords = \lyricmode { one two three four }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { << \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "voice" \mel >> \new Lyrics \lyricsto "voice" \verseWords >> \layout {} \midi {} }
