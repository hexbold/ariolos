% expect: music.unsupported
% what: \afterGrace
\version "2.26.0"
\language "english"

\header { title = "aftergrace" tagline = ##f }

% A grace note after its main note.

mel.1 = { \afterGrace c''2 { d''16 } c''2 }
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
