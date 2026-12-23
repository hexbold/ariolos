\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

mel.1 = { c''1 }
% @todo this take sounds better, use it instead
%{ @todo: or this one %}
%@allow piano.span
alt.1 = { e''1 % @ alto line, not used
}
mel.2 = { d''1 }
alt.2 = { f''1 %{ @allow is not needed here %} } % @ second take

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
