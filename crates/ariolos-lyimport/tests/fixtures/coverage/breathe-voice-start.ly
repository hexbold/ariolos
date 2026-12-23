% expect: music.unattached
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-voice-start" tagline = ##f }

% A breath mark first in a voice of << \\ >>.

mel.1 = { c''2 << { \breathe d''2 } \\ { b'2 } >> }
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
