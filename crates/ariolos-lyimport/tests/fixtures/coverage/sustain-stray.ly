% expect: music.spanner
% what: pedal:close
\version "2.26.0"
\language "english"

\header { title = "sustain-stray" tagline = ##f }

% A pedal release with no pedal down.

mel.1 = { c''2\sustainOff c''2 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
