\version "2.26.0"
\language "english"

\header { title = "Tie into a Chord" tagline = ##f }

% Note to chord (one head tied), chord to chord.

mel.1 = { c'4~ <c' e'>4 <f' a'>4~ <f' a'>4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
