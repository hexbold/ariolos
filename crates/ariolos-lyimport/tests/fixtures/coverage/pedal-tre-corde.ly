% expect: music.unsupported
% what: \treCorde
\version "2.26.0"
\language "english"

\header { title = "pedal-tre-corde" tagline = ##f }

% The release of the una corda pedal.

mel.1 = { c''1\treCorde }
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
