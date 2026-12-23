\version "2.26.0"
\language "english"

\header {
  title = "Measure Comments"
  tagline = ##f
}

% A block comment
% over two lines

% melody: the opening phrase
% inside the bar
% bass: the root
mel.1  = { c''4 d''4 e''2 }
bass.1 = { c1             }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

% line comment

bassline = { \clef bass \key c \major \time 4/4 \bass.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \melody
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
