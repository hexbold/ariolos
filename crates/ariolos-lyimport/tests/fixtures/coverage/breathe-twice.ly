% expect: music.unattached
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-twice" tagline = ##f }

% A breath mark and a caesura after one note.

mel.1 = { c''2 \breathe \caesura c''2 }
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
