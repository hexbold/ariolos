% expect: music.unattached
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-after-grace" tagline = ##f }

% A breath mark after grace notes, before the note they lead to.

mel.1 = { c''2 \grace { d''16 } \breathe c''2 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
