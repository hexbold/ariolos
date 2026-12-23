\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

%{
COMPOSITION NOTES
  Form:
    A  1-2   theme
    B  3-4   answer

  Second paragraph after a blank line.
%}

%{ just a note %}
mel.1 = { c''2 %{ the root,
  held %} d''2 } %{ first bar %}
%{ a block
     of two lines %}
mel.2 = { e''2 f''2 }

melody = {
  \clef treble \key c \major \time 4/4
  %{ assembly
     block %}
  \mel.1 | \mel.2 |
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
