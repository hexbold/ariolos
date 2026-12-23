\version "2.26.0"
\language "english"

\header { title = "Text end mark" tagline = ##f }

% A text at the end of a bar line, as wave E1b draws it.
mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \textEndMark "to Coda" \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
