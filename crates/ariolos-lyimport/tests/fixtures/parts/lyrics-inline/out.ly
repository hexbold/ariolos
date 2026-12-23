\version "2.26.0"
\language "english"

\header {
  title = "Inline Lyrics"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''2 }

mel.2 = { g''2 e''2 }

leadWords = \lyricmode { Hel -- lo, "o'er" the world }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Voice" midiInstrument = "choir aahs" } \new Voice = "lead" \melody
    \new Lyrics \lyricsto "lead" \leadWords
  >>
  \layout {}
  \midi {}
}
