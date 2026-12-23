\version "2.26.0"
\language "english"

\header { title = "Fewer Lines That Nest" tagline = ##f }

% Twenty bars, each opening on a high note over the treble staff and closing on a low note under
% the bass staff: a system's high notes stand beside the low notes of the system above, so
% the systems nest. At 2.7 to 2.8 mm the cheapest lines (five of four bars) take two pages;
% four lines of five bars fit one page, at little more cost. Systems of their mean height as
% boxes would not nest and need two pages for four lines too. At 2.6 mm the five lines fit
% one page with their staves moved together, and the four would need a line squeezed past
% the force allowed without saving a page: the five stay.

pnoR.1 = { c''''4 g'4 a'4 b'4 }
pnoL.1 = { c4 e4 g4 c,,4 }

pnoR.2 = { c''''4 g'4 a'4 b'4 }
pnoL.2 = { c4 e4 g4 c,,4 }

pnoR.3 = { c''''4 g'4 a'4 b'4 }
pnoL.3 = { c4 e4 g4 c,,4 }

pnoR.4 = { c''''4 g'4 a'4 b'4 }
pnoL.4 = { c4 e4 g4 c,,4 }

pnoR.5 = { c''''4 g'4 a'4 b'4 }
pnoL.5 = { c4 e4 g4 c,,4 }

pnoR.6 = { c''''4 g'4 a'4 b'4 }
pnoL.6 = { c4 e4 g4 c,,4 }

pnoR.7 = { c''''4 g'4 a'4 b'4 }
pnoL.7 = { c4 e4 g4 c,,4 }

pnoR.8 = { c''''4 g'4 a'4 b'4 }
pnoL.8 = { c4 e4 g4 c,,4 }

pnoR.9 = { c''''4 g'4 a'4 b'4 }
pnoL.9 = { c4 e4 g4 c,,4 }

pnoR.10 = { c''''4 g'4 a'4 b'4 }
pnoL.10 = { c4 e4 g4 c,,4 }

pnoR.11 = { c''''4 g'4 a'4 b'4 }
pnoL.11 = { c4 e4 g4 c,,4 }

pnoR.12 = { c''''4 g'4 a'4 b'4 }
pnoL.12 = { c4 e4 g4 c,,4 }

pnoR.13 = { c''''4 g'4 a'4 b'4 }
pnoL.13 = { c4 e4 g4 c,,4 }

pnoR.14 = { c''''4 g'4 a'4 b'4 }
pnoL.14 = { c4 e4 g4 c,,4 }

pnoR.15 = { c''''4 g'4 a'4 b'4 }
pnoL.15 = { c4 e4 g4 c,,4 }

pnoR.16 = { c''''4 g'4 a'4 b'4 }
pnoL.16 = { c4 e4 g4 c,,4 }

pnoR.17 = { c''''4 g'4 a'4 b'4 }
pnoL.17 = { c4 e4 g4 c,,4 }

pnoR.18 = { c''''4 g'4 a'4 b'4 }
pnoL.18 = { c4 e4 g4 c,,4 }

pnoR.19 = { c''''4 g'4 a'4 b'4 }
pnoL.19 = { c4 e4 g4 c,,4 }

pnoR.20 = { c''''4 g'4 a'4 b'4 }
pnoL.20 = { c4 e4 g4 c,,4 }

rhPart = { \clef treble \key c \major \time 4/4 \pnoR.1 | \pnoR.2 | \pnoR.3 | \pnoR.4 | \pnoR.5 | \pnoR.6 | \pnoR.7 | \pnoR.8 | \pnoR.9 | \pnoR.10 | \pnoR.11 | \pnoR.12 | \pnoR.13 | \pnoR.14 | \pnoR.15 | \pnoR.16 | \pnoR.17 | \pnoR.18 | \pnoR.19 | \pnoR.20 | \bar "|." }
lhPart = { \clef bass \key c \major \time 4/4 \pnoL.1 | \pnoL.2 | \pnoL.3 | \pnoL.4 | \pnoL.5 | \pnoL.6 | \pnoL.7 | \pnoL.8 | \pnoL.9 | \pnoL.10 | \pnoL.11 | \pnoL.12 | \pnoL.13 | \pnoL.14 | \pnoL.15 | \pnoL.16 | \pnoL.17 | \pnoL.18 | \pnoL.19 | \pnoL.20 | \bar "|." }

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
