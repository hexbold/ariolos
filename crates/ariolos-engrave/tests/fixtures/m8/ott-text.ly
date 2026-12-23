\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \ottava #1 c'''4\(-.\ff^"bright" d'''4-> e'''4^\fermata f'''4\) \ottava #0 }
words = \lyricmode { one two three four }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score { << \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "singer" \mel >> \new Lyrics \lyricsto "singer" \words >> \layout {} \midi {} }
