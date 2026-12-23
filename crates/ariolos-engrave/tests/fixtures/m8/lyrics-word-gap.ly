\version "2.26.0"
\language "english"
\header { title = "Words sharing a note" tagline = ##f }

mel.1 = { c'4 e'4 g'4 e'4 }
mel.2 = { c'4 e'4 g'4 c''4 }
verseOne = \lyricmode { "a b" a b "sil ben" "é té" a_b a b }
melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }
\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
