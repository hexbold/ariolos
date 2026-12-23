\version "2.26.0"
\language "english"

\header {
  title = "Stray End in a Song"
  tagline = ##f
}

% A slur end with no slur open, in a voice with lyrics: it holds no melisma.
mel.1 = { c''4 d''4 e''4( f''4) }

mel.2 = { g''2 e''2 }

words = \lyricmode { Sing a long now ah }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } <<
      \new Voice = "melody" \melody
    >>
    \new Lyrics \lyricsto "melody" \words
  >>
  \layout {}
  \midi {}
}
