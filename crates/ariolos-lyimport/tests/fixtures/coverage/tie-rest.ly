% expect: music.tie
\version "2.26.0"
\language "english"

\header { title = "tie-rest" tagline = ##f }

% A tie on a rest.

mel.1 = { c''2 r2~ }
mel.2 = { r2 c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
