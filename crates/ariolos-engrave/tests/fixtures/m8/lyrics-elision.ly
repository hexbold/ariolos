\version "2.26.0"
\language "english"

\header { title = "Lyric elisions" tagline = ##f }

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''4 g''4 a''4 g''4 }

verseOne = \lyricmode { che~a "che~a" a~e~i "a~e~i" a~.~i "po~è~me" lit~tle fin }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
