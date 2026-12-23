% expect: music.unsupported
% what: \unaCorda
\version "2.26.0"
\language "english"

\header { title = "pedal-una-corda" tagline = ##f }

% The una corda pedal.

mel.1 = { c''1\unaCorda }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
