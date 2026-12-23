% expect: music.unattached
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-after-spacer" tagline = ##f }

% A caesura after a spacer.

mel.1 = { c''2 s2 \caesura }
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
