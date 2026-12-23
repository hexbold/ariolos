\version "2.26.0"
\language "english"

\header {
  title = "Alt comment"
  tagline = ##f
}

music.1 = { c'1 }

music.2 = { d'1 }

music.3 = { e'1 }

music = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \music.1 | } \alternative {
    { \music.2 | }
    {
      % between the endings
      \music.3 |
    }
  }
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \music
  \layout {}
  \midi {}
}
