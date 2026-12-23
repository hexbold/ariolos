\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 1 === C: I
mel.1 = { c''1 }
% === BAR 1 === alternative take, not used
% (kept for later)
alt.1 = { e''2 % inner note of the alt take
  g''2 }
%@allow piano.span
mel.2 = { d''1 }
% === BAR 3 === sketch only
mel.3 = { e''1 }

% an unused helper with notes
sketch = { c''4 % inner sketch comment
  d''4 e''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
