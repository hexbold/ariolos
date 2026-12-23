\version "2.26.0"
\language "english"

\header {
  title = "Voice"
  tagline = ##f
}

sop.1 = { g'4 a'4 }

sop.2 = { b'2 }

sop = { \clef treble \key c \major \time 2/4 \sop.1 | \sop.2 | }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \new Voice = "sop" \sop
  \layout {}
  \midi {}
}
