% expect: music.unattached
% what: arpeggio:rest
\version "2.26.0"
\language "english"

\header { title = "arpeggio-rest" tagline = ##f }

% An arpeggio on a rest.

mel.1 = { r4\arpeggio c''4 d''2 }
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
