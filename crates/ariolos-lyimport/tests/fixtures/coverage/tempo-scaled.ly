% expect: music.unsupported
% what: tempo:form
\version "2.26.0"
\language "english"

\header { title = "tempo-scaled" tagline = ##f }

% A scaled tempo unit.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4*2 = 60
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
