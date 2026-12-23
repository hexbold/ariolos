\version "2.26.0"
\language "english"

\header {
  title = "Lyrics unfold"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }

mel.2 = { c''4 d''4 e''2 }

mel.3 = { f''1 }

vWords = \lyricmode { a b c d e f g }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }

\score {
  <<
    \new Staff \with { midiInstrument = "acoustic grand" } \new Voice = "v" \mel
    \new Lyrics \lyricsto "v" \vWords
  >>
  \layout {}
  \midi {}
}
