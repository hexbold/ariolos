% expect: set.midpiece
% what: \instrumentSwitch
\version "2.26.0"
\language "english"

\header { title = "instrument-switch" tagline = ##f }

% An instrument change in the assembly.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \instrumentSwitch "flute" \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
