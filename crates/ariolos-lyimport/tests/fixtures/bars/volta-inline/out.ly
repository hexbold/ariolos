\version "2.26.0"
\language "english"

\header {
  title = "Volta three"
  tagline = ##f
}

music.1 = { c'1 }

music.2 = { d'1 }

music.3 = { e'1 }

music.4 = { f'1 }

music.5 = { a'1 }

music = {
  \clef treble \key c \major \time 4/4
  \repeat volta 3 { \music.1 | \music.2 | } \alternative { { \music.3 | } { \music.4 | } }
  \music.5 |
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \music
  \layout {}
  \midi {}
}
