\version "2.26.0"
\language "english"

\header { title = "A Hairpin Beside Another Voice's Mark" tagline = ##f }

% A hairpin that ends where the other voice has a dynamic stops before that dynamic on its own
% row, and runs to the end of its note where the dynamic stands on another row (bar 2).

% Bar 1: the hairpin of the upper voice ends where the lower voice has a dynamic.
% Bar 2: the hairpin of the lower voice ends where the upper voice has a dynamic and starts one.
% Bar 3: the hairpin of the upper voice ends where it starts a word, the lower voice has a dynamic.

fl.1 = { << { c''4\<  d''4  e''4\!  f''4 } \\ { e'4  f'4  g'4\mf  a'4 } >> }
fl.2 = { << { c''2  d''4\ff\<  e''4\p } \\ { e'2\>  f'4\!  g'8\mf\<  a'8\ff } >> }
fl.3 = { << { c''4_\markup { \italic "cantabile" }\<  d''4  e''4\!_\markup { \italic "leggiero" }\dim  f''4\! } \\ { e'4  f'4_\markup { \italic "poco a poco" }  g'4->\mf  a'4 } >> }
fl.4 = { c''1 }

flPart = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flPart
  \layout {}
  \midi {}
}
