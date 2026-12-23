\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 1-3 === Theme over three bars
mel.1 = { c''1 | d''1 }
% === BAR 3 === end of theme; bar 2 was the climb
mel.3 = { e''1 }
% === BAR 4-5 === Answer (bars 4-5)
mel.4 = { f''1 | g''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.4 | \mel.1 | \mel.3 | \mel.4 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
