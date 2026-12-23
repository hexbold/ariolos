\version "2.26.0"
\language "english"
\header { title = "Square coda" tagline = ##f }
% The square coda beside the round one, above and below.
mel.1 = { c''2\coda c''2\varcoda }
mel.2 = { a'2_\coda a'2_\varcoda }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
