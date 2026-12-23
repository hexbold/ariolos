\version "2.26.0"
\language "english"

\header {
  title = "Alias Rebound"
  tagline = ##f
}

mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

melodyWords = \lyricmode { one two three four five }
altoWords = \melodyWords
melodyWords = \lyricmode { a b c d e }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \new Voice = "melody" \melody
    \new Lyrics \lyricsto "melody" \altoWords
  >>
  \layout {}
  \midi {}
}
