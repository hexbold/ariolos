% expect: music.unsupported
% what: \sostenutoOn
\version "2.26.0"
\language "english"

\header { title = "pedal-sostenuto" tagline = ##f }

% The sostenuto pedal.

mel.1 = { c''2\sostenutoOn d''2\sostenutoOff }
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
