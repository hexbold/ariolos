\version "2.26.0"
\language "english"

\header {
  title = "Verses"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 g''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

verseOne = \lyricmode {
  \set stanza = "1."
  So che~a te ri -- tor -- no.
}

verseTwo = \lyricmode {
  \set stanza = "2."
  Ring the
  \set ignoreMelismata = ##t
  mer -- ry
  \unset ignoreMelismata
  bells.
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } \new Voice = "melody" \melody
    \new Lyrics \lyricsto "melody" \verseOne
    \new Lyrics \lyricsto "melody" \verseTwo
  >>
  \layout {}
  \midi {}
}
