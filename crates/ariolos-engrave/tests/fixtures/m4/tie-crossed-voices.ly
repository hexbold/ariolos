\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices" tagline = ##f }

% Two voices on one staff, the first (stems up) below the second where both are tied.
% Bars 1 to 8: b-flat under d, a third apart, tied inside the bar and over each bar line. The
% two ties take the sides of a chord's ties (the upper head's above, the lower head's below)
% and never cross; where a bar starts a line, the two stubs stand apart before the flat.
% Bar 9 the same a second apart, bar 10 a fifth apart.
% The voices' own sides stay: bar 11 an octave apart (the ties do not meet), bar 12 not
% crossed, bar 13 two ties leaving one chord (a known gap: the d'' and b-flat ties cross; each
% runs from its head to its head, none moved past the other voice's stem, notation-recheck-5-2).

up.1 = { cs''4 f''4 bf'4~ bf'4~ }
lo.1 = { e''4 a'4 d''4~ d''4~ }

up.2 = { bf'4 f''4 bf'4~ bf'4~ }
lo.2 = { d''4 a'4 d''4~ d''4~ }

up.3 = { bf'4 f''4 bf'4~ bf'4~ }
lo.3 = { d''4 a'4 d''4~ d''4~ }

up.4 = { bf'4 f''4 bf'4~ bf'4~ }
lo.4 = { d''4 a'4 d''4~ d''4~ }

up.5 = { bf'4 f''4 bf'4~ bf'4~ }
lo.5 = { d''4 a'4 d''4~ d''4~ }

up.6 = { bf'4 f''4 bf'4~ bf'4~ }
lo.6 = { d''4 a'4 d''4~ d''4~ }

up.7 = { bf'4 f''4 bf'4~ bf'4~ }
lo.7 = { d''4 a'4 d''4~ d''4~ }

up.8 = { bf'4 f''4 e''2 }
lo.8 = { d''4 a'4 g'2 }

up.9 = { a'2~ a'2 }
lo.9 = { b'2~ b'2 }

up.10 = { g'2~ g'2 }
lo.10 = { d''2~ d''2 }

up.11 = { c'2~ c'2 }
lo.11 = { c''2~ c''2 }

up.12 = { d''2~ d''2 }
lo.12 = { bf'2~ bf'2 }

up.13 = { <g' bf'>2~ <g' bf'>2 }
lo.13 = { d''2~ d''2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \up.11 | \up.12 | \up.13 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \lo.11 | \lo.12 | \lo.13 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
