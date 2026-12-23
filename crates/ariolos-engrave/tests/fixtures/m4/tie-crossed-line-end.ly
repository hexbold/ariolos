\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices At Line Ends" tagline = ##f }

% Two voices on one staff, the first (stems up) below the second, only one of them tied, every
% bar tied over its bar line, so every line end falls on such a tie. Where the other voice's
% head stands beside the tied one, a tie drawn whole starts after or ends before that head's
% stem (tie-crossed-one-voice.ly). The half of a tie broken at a line end or start has only its
% one head: it moves only past a stem right at its end, never past the other voice's head as
% well, and otherwise keeps its path from its head and crosses the stem (notation-recheck-5-1).
% Bars 1 to 6: quarters a fourth apart, the second voice tied from the left head. Bars 7 to
% 12: beamed eighths a second apart. Bars 13 to 18: halves a fifth apart. Bars 19 to 24: the
% first voice tied into the right head, beside the other voice's stem at the start of the next
% bar or line. Bars 25 to 30: a dotted half whose dot stands below it, over the other voice's
% head a fourth below; the tie starts after the dot and the other voice's stem right after it,
% a line end's half too (the third above at the tie's end keeps it on its voice's side).

up.1 = { g'4 g'4 g'4 g'4 }
lo.1 = { c''4 c''4 c''4 c''4~ }

up.2 = { g'4 g'4 g'4 g'4 }
lo.2 = { c''4 c''4 c''4 c''4~ }

up.3 = { g'4 g'4 g'4 g'4 }
lo.3 = { c''4 c''4 c''4 c''4~ }

up.4 = { g'4 g'4 g'4 g'4 }
lo.4 = { c''4 c''4 c''4 c''4~ }

up.5 = { g'4 g'4 g'4 g'4 }
lo.5 = { c''4 c''4 c''4 c''4~ }

up.6 = { g'4 g'4 g'4 g'4 }
lo.6 = { c''4 c''4 c''4 c''4~ }

up.7 = { b'8 b'8 b'8 b'8 b'8 b'8 b'8 b'8 }
lo.7 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8~ }

up.8 = { b'8 b'8 b'8 b'8 b'8 b'8 b'8 b'8 }
lo.8 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8~ }

up.9 = { b'8 b'8 b'8 b'8 b'8 b'8 b'8 b'8 }
lo.9 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8~ }

up.10 = { b'8 b'8 b'8 b'8 b'8 b'8 b'8 b'8 }
lo.10 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8~ }

up.11 = { b'8 b'8 b'8 b'8 b'8 b'8 b'8 b'8 }
lo.11 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8~ }

up.12 = { b'8 b'8 b'8 b'8 b'8 b'8 b'8 b'8 }
lo.12 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 c''8~ }

up.13 = { f'2 f'2 }
lo.13 = { c''2 c''2~ }

up.14 = { f'2 f'2 }
lo.14 = { c''2 c''2~ }

up.15 = { f'2 f'2 }
lo.15 = { c''2 c''2~ }

up.16 = { f'2 f'2 }
lo.16 = { c''2 c''2~ }

up.17 = { f'2 f'2 }
lo.17 = { c''2 c''2~ }

up.18 = { f'2 f'2 }
lo.18 = { c''2 c''2~ }

up.19 = { b'2 b'2~ }
lo.19 = { c''2 c''2 }

up.20 = { b'2 b'2~ }
lo.20 = { c''2 c''2 }

up.21 = { b'2 b'2~ }
lo.21 = { c''2 c''2 }

up.22 = { b'2 b'2~ }
lo.22 = { c''2 c''2 }

up.23 = { b'2 b'2~ }
lo.23 = { c''2 c''2 }

up.24 = { b'2 b'2~ }
lo.24 = { c''2 c''2 }

up.25 = { b'4 a'4 s2 }
lo.25 = { c''4 d''2.~ }

up.26 = { f''4 a'4 s2 }
lo.26 = { d''4 d''2.~ }

up.27 = { f''4 a'4 s2 }
lo.27 = { d''4 d''2.~ }

up.28 = { f''4 a'4 s2 }
lo.28 = { d''4 d''2.~ }

up.29 = { f''4 a'4 s2 }
lo.29 = { d''4 d''2.~ }

up.30 = { f''4 a'4 s2 }
lo.30 = { d''4 d''2.~ }

up.31 = { f''4 a'4 s2 }
lo.31 = { d''4 d''2. }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \up.11 | \up.12 | \up.13 | \up.14 | \up.15 | \up.16 | \up.17 | \up.18 | \up.19 | \up.20 | \up.21 | \up.22 | \up.23 | \up.24 | \up.25 | \up.26 | \up.27 | \up.28 | \up.29 | \up.30 | \up.31 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \lo.11 | \lo.12 | \lo.13 | \lo.14 | \lo.15 | \lo.16 | \lo.17 | \lo.18 | \lo.19 | \lo.20 | \lo.21 | \lo.22 | \lo.23 | \lo.24 | \lo.25 | \lo.26 | \lo.27 | \lo.28 | \lo.29 | \lo.30 | \lo.31 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
