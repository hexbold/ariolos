\version "2.26.0"
\language "english"

\header { title = "Tied Beside Struck" tagline = ##f }

% Two voices on one staff: a head tied in from the note before stands beside a struck head on
% the same line and octave with another alteration (bar 1 e and e-flat, bar 2 b-flat and b,
% bar 4 c tied over the bar line beside c-sharp). Each head of such a pair prints its sign; the
% tie ends before the signs. Bar 5: a tied head beside a struck head a third away, no sign.

up.1 = { e''4~ e''4 g''2 }
lo.1 = { c''4 ef''4 b'2 }

up.2 = { bf'2~ bf'4 r4 }
lo.2 = { g'2 b'4 r4 }

up.3 = { a''2 c''2~ }
lo.3 = { f'2 e'2 }

up.4 = { c''4 e''4 g''2~ }
lo.4 = { cs''4 b'4 b'2 }

up.5 = { g''4 f''4 e''2 }
lo.5 = { e''4 d''4 c''2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
