\version "2.26.0"
\language "english"

\header { title = "Dynamic at a Group Bar Line" tagline = ##f }

% Bracketed group: the bar lines run through the gap between the staves. The dynamic under the
% first note of bar 2 of the upper staff keeps clear of the bar line; the one below the lowest
% staff has no bar line to mind.

vna.1 = { R1 }
vc.1 = { R1 }

vna.2 = { a''1\ppp~ }
vc.2 = { <g, d>1\ppp }

vna.3 = { a''1 }
vc.3 = { <g, d>1 }

vnaPart = {
  \clef treble \key d \minor \time 4/4
  \vna.1 | \vna.2 | \vna.3 | \bar "|."
}
vcPart = {
  \clef bass \key d \minor \time 4/4
  \vc.1 | \vc.2 | \vc.3 | \bar "|."
}

\score {
  \new StaffGroup <<
    \new Staff \with { instrumentName = "Violins" midiInstrument = "violin" } \vnaPart
    \new Staff \with { instrumentName = "Cellos" midiInstrument = "cello" } \vcPart
  >>
  \layout {}
  \midi {}
}
