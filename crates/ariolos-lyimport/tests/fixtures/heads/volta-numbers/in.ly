\version "2.26.0"
\language "english"

\header { title = "Numbered Endings" tagline = ##f }

mel.1 = { c''2 d''2 }
mel.2 = { e''1 }
mel.3 = { d''1 }
mel.4 = { g'2 a'2 }
mel.5 = { b'1 }
mel.6 = { c''1 }
mel.7 = { e''1 }
mel.8 = { f''1 }
mel.9 = { g''1 }
mel.10 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | }
  \alternative {
    \volta 1 { \mel.2 | }
    \volta 2 { \mel.3 | }
  }
  \repeat volta 3 { \mel.4 | }
  \alternative {
    \volta 1,2 { \mel.5 | }
    % the last time
    \volta 3 { \mel.6 | }
  }
  % LilyPond 2.24: the endings inside the repeat
  \repeat volta 2 {
    \mel.7 |
    \alternative {
      \volta 1 { \mel.8 | }
      \volta 2 { \mel.9 | }
    }
  }
  \mel.10 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
