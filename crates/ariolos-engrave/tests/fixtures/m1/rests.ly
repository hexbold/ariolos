\version "2.26.0"
\language "english"

\header { title = "Rests" tagline = ##f }

% Quarter, eighth and dotted-quarter rests, then a whole-bar rest.

mel.1 = { c'4 r4 e'8 r8 g'8 r8 }
mel.2 = { r4. c'8 r2 }
mel.3 = { R1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
