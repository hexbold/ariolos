\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

mel.1 = { c''1 }

mel.2 = { d''1 }

mel.3 = { e''1 }

mel.4 = { f''1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 |
  \repeat volta 2 { \mel.2 | } \alternative {
    {
      % first ending
      \mel.3 |
    }
    {
      % second ending follows
      \mel.4 |
    }
  }
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
