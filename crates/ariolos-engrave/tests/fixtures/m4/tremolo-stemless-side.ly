\version "2.26.0"
\language "english"

\header { title = "Tremolo Strokes Of Whole Notes" tagline = ##f }

% Bars 1 to 6: whole notes with tremolo strokes, on, above and below the middle line. Bars 7 to
% 12: the same pitches as half notes. The strokes stand on the side the stem takes.

timp.1 = { d1:32 }
timp.2 = { a1:32 }
timp.3 = { g,1:32 }
timp.4 = { e1:32 }
timp.5 = { c1:32 }
timp.6 = { <b, f>1:32 }

timp.7 = { d2 r2 }
timp.8 = { a2 r2 }
timp.9 = { g,2 r2 }
timp.10 = { e2 r2 }
timp.11 = { c2 r2 }
timp.12 = { <b, f>2 r2 }

timpani = {
  \clef bass \key c \major \time 4/4
  \timp.1 | \timp.2 | \timp.3 | \timp.4 | \timp.5 | \timp.6 |
  \timp.7 | \timp.8 | \timp.9 | \timp.10 | \timp.11 | \timp.12 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Timpani" midiInstrument = "timpani" } \timpani
  \layout {}
  \midi {}
}
