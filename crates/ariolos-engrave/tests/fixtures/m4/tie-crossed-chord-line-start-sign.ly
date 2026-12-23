\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices At A Line Start Before A Sign" tagline = ##f }

% Crossed voices where the first voice ties both heads of its chord. Every bar but the last is
% tied over its bar line, so lines start on these ties at the default size and at 2.2 and 3.0
% mm. Where a line starts, the flat of the b-flat is printed again and the ties stop before it
% as short stubs: the d'' tie above, the chord's ties below, apart.

up.1 = { <g' bf'>2~ <g' bf'>2~ }
lo.1 = { d''2~      d''2~ }

up.2 = { <g' bf'>2~ <g' bf'>2~ }
lo.2 = { d''2~      d''2~ }

up.3 = { <g' bf'>2~ <g' bf'>2~ }
lo.3 = { d''2~      d''2~ }

up.4 = { <g' bf'>2~ <g' bf'>2~ }
lo.4 = { d''2~      d''2~ }

up.5 = { <g' bf'>2~ <g' bf'>2~ }
lo.5 = { d''2~      d''2~ }

up.6 = { <g' bf'>2~ <g' bf'>2~ }
lo.6 = { d''2~      d''2~ }

up.7 = { <g' bf'>2~ <g' bf'>2~ }
lo.7 = { d''2~      d''2~ }

up.8 = { <g' bf'>2~ <g' bf'>2~ }
lo.8 = { d''2~      d''2~ }

up.9 = { <g' bf'>2~ <g' bf'>2~ }
lo.9 = { d''2~      d''2~ }

up.10 = { <g' bf'>2~ <g' bf'>2~ }
lo.10 = { d''2~      d''2~ }

up.11 = { <g' bf'>2~ <g' bf'>2~ }
lo.11 = { d''2~      d''2~ }

up.12 = { <g' bf'>2~ <g' bf'>2~ }
lo.12 = { d''2~      d''2~ }

up.13 = { <g' bf'>2~ <g' bf'>2~ }
lo.13 = { d''2~      d''2~ }

up.14 = { <g' bf'>2~ <g' bf'>2~ }
lo.14 = { d''2~      d''2~ }

up.15 = { <g' bf'>2~ <g' bf'>2~ }
lo.15 = { d''2~      d''2~ }

up.16 = { <g' bf'>2~ <g' bf'>2~ }
lo.16 = { d''2~      d''2~ }

up.17 = { <g' bf'>2~ <g' bf'>2~ }
lo.17 = { d''2~      d''2~ }

up.18 = { <g' bf'>2~ <g' bf'>2~ }
lo.18 = { d''2~      d''2~ }

up.19 = { <g' bf'>2~ <g' bf'>2~ }
lo.19 = { d''2~      d''2~ }

up.20 = { <g' bf'>2~ <g' bf'>2~ }
lo.20 = { d''2~      d''2~ }

up.21 = { <g' bf'>2~ <g' bf'>2~ }
lo.21 = { d''2~      d''2~ }

up.22 = { <g' bf'>2~ <g' bf'>2~ }
lo.22 = { d''2~      d''2~ }

up.23 = { <g' bf'>2~ <g' bf'>2~ }
lo.23 = { d''2~      d''2~ }

up.24 = { <g' bf'>2~ <g' bf'>2 }
lo.24 = { d''2~      d''2 }

upPart = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \up.3 | \up.4 | \up.5 | \up.6 | \up.7 | \up.8 | \up.9 | \up.10 | \up.11 | \up.12 | \up.13 | \up.14 | \up.15 | \up.16 | \up.17 | \up.18 | \up.19 | \up.20 | \up.21 | \up.22 | \up.23 | \up.24 | \bar "|."
}
loPart = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \lo.1 | \lo.2 | \lo.3 | \lo.4 | \lo.5 | \lo.6 | \lo.7 | \lo.8 | \lo.9 | \lo.10 | \lo.11 | \lo.12 | \lo.13 | \lo.14 | \lo.15 | \lo.16 | \lo.17 | \lo.18 | \lo.19 | \lo.20 | \lo.21 | \lo.22 | \lo.23 | \lo.24 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } <<
    \new Voice = "upPart" \upPart
    \new Voice = "loPart" \loPart
  >>
  \layout {}
  \midi {}
}
