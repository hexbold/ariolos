\version "2.26.0"
\language "english"

\header {
  title = "Late Slur End"
  tagline = ##f
}

melody.1 = { c''8 b'8 a'8 g'8 a'2( }

melody.2 = { a'2) a'2 }

melody = { \clef treble \key c \major \time 4/4 \melody.1 | \melody.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "oboe" } \melody
  \layout {}
  \midi {}
}
