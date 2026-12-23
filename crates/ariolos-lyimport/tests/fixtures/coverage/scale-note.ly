% expect: music.unsupported
% what: *2
\version "2.26.0"
\language "english"

\header { title = "scale-note" tagline = ##f }

% A note with a duration factor.

mel.1 = { c''4*2 d''2 }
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
