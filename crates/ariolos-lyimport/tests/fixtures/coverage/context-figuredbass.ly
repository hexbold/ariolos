% expect: staff.context
% what: FiguredBass
\version "2.26.0"
\language "english"

\header { title = "context-figuredbass" tagline = ##f }

% Figured bass as a context.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \mel
    \new FiguredBass { \figuremode { <6>1 <5>1 } }
  >>
  \layout {}
  \midi {}
}
