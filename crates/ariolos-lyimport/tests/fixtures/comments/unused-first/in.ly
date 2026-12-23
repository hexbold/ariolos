\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 1 === alternative take, not used
alt.1 = { e''1 }
% === BAR 1 === C: I
mel.1 = { c''1 }
alt.2 = { f''1 }
% === BAR 2 === G: V
mel.2 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
