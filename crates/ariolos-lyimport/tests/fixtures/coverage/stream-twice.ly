% expect: asm.streams
\version "2.26.0"
\language "english"

\header { title = "stream-twice" tagline = ##f }

% One stream shown by two staves.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \mel
    \new Staff \with { midiInstrument = "violin" } \mel
  >>
  \layout {}
  \midi {}
}
