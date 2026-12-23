\version "2.26.0"
\language "english"

\header { title = "No Lone Last Bar Of Half A Line" tagline = ##f }

% Nine bars of running sixteenths, each bar about two fifths of a line: two fit the first
% line, three a later one. Two and then threes leave the ninth bar alone on a fourth line
% (2 + 3 + 3 + 1); the lines above take it in, the first squeezed by about half its white
% space (3 + 3 + 3).

pnoR.1 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.1 = { <g, d>2 <g, d>2 }

pnoR.2 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.2 = { <g, d>2 <g, d>2 }

pnoR.3 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.3 = { <g, d>2 <g, d>2 }

pnoR.4 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.4 = { <g, d>2 <g, d>2 }

pnoR.5 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.5 = { <g, d>2 <g, d>2 }

pnoR.6 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.6 = { <g, d>2 <g, d>2 }

pnoR.7 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.7 = { <g, d>2 <g, d>2 }

pnoR.8 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.8 = { <g, d>2 <g, d>2 }

pnoR.9 = { g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 g'16 a'16 b'16 a'16 g'16 a'16 b'16 d''16 }
pnoL.9 = { <g, d>2 <g, d>2 }

rhPart = { \clef treble \key g \major \time 4/4 \tempo 4 = 96 \pnoR.1 | \pnoR.2 | \pnoR.3 | \pnoR.4 | \pnoR.5 | \pnoR.6 | \pnoR.7 | \pnoR.8 | \pnoR.9 | \bar "|." }
lhPart = { \clef bass \key g \major \time 4/4 \pnoL.1 | \pnoL.2 | \pnoL.3 | \pnoL.4 | \pnoL.5 | \pnoL.6 | \pnoL.7 | \pnoL.8 | \pnoL.9 | \bar "|." }

\score {
  <<
    \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
      \new Staff \rhPart
      \new Staff \lhPart
    >>
  >>
  \layout {}
  \midi {}
}
