\version "2.26.0"
\language "english"

\header { title = "Combine Crossed Sign" tagline = ##f }

% Two oboes; the second crosses above the first, a third apart, and the lower note (the first
% oboe's, stem up) carries a sign: bar 1 c-sharp below e, bar 2 b-flat below d and f-sharp below
% a, bar 3 a pair of signed notes and a pair of dotted notes, bar 4 b-flat below a dotted d,
% bar 5 b-flat below a d tied in.
% Combined, the heads of such a moment stand side by side and every sign stands left of both
% heads, never between them; the dot of the second oboe alone stays beside its own head, and
% the tie into the second oboe's head ends before the first oboe's sign.

oba.1 = { e''2 cs''4 r4 }
obb.1 = { g''2 e''4 r4 }

oba.2 = { bf'4 a'4 fs'4 g'4 }
obb.2 = { d''2 a'4 b'4 }

oba.3 = { cs''2 bf'4. r8 }
obb.3 = { ef''2 d''4. r8 }

oba.4 = { bf'2 e''4 f''4 }
obb.4 = { d''4. c''8 c''4 d''4 }

oba.5 = { g'4 a'4 bf'4 r4 }
obb.5 = { d''2~ d''4 r4 }

oboeOne = {
  \clef treble \key c \major \time 4/4
  \oba.1 | \oba.2 | \oba.3 | \oba.4 | \oba.5 | \bar "|."
}
oboeTwo = {
  \clef treble \key c \major \time 4/4
  \obb.1 | \obb.2 | \obb.3 | \obb.4 | \obb.5 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Oboe 1" shortInstrumentName = "Ob. 1" midiInstrument = "oboe" } \oboeOne
    \new Staff \with { instrumentName = "Oboe 2" shortInstrumentName = "Ob. 2" midiInstrument = "oboe" } \oboeTwo
  >>
  \layout {}
  \midi {}
}
