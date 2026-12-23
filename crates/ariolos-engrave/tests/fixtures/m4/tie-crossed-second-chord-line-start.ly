\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices A Second From A Chord At Line Starts" tagline = ##f }

% Crossed voices, both tied, the first voice tying a chord whose upper head stands on a line a
% second below the second voice's note. Every bar but the last is tied over its bar line, so
% lines start on these ties at the default size and at 2.2 and 3.0 mm. The c'' tie curves up
% and the chord's ties down, so neither half runs through the other voice's head beside it.

up.1 = { <f' b'>2~ <f' b'>2~ }
lo.1 = { c''2~     c''2~ }

up.2 = { <f' b'>2~ <f' b'>2~ }
lo.2 = { c''2~     c''2~ }

up.3 = { <f' b'>2~ <f' b'>2~ }
lo.3 = { c''2~     c''2~ }

up.4 = { <f' b'>2~ <f' b'>2~ }
lo.4 = { c''2~     c''2~ }

up.5 = { <f' b'>2~ <f' b'>2~ }
lo.5 = { c''2~     c''2~ }

up.6 = { <f' b'>2~ <f' b'>2~ }
lo.6 = { c''2~     c''2~ }

up.7 = { <f' b'>2~ <f' b'>2~ }
lo.7 = { c''2~     c''2~ }

up.8 = { <f' b'>2~ <f' b'>2~ }
lo.8 = { c''2~     c''2~ }

up.9 = { <f' b'>2~ <f' b'>2~ }
lo.9 = { c''2~     c''2~ }

up.10 = { <f' b'>2~ <f' b'>2~ }
lo.10 = { c''2~     c''2~ }

up.11 = { <f' b'>2~ <f' b'>2~ }
lo.11 = { c''2~     c''2~ }

up.12 = { <f' b'>2~ <f' b'>2~ }
lo.12 = { c''2~     c''2~ }

up.13 = { <f' b'>2~ <f' b'>2~ }
lo.13 = { c''2~     c''2~ }

up.14 = { <f' b'>2~ <f' b'>2~ }
lo.14 = { c''2~     c''2~ }

up.15 = { <f' b'>2~ <f' b'>2~ }
lo.15 = { c''2~     c''2~ }

up.16 = { <f' b'>2~ <f' b'>2~ }
lo.16 = { c''2~     c''2~ }

up.17 = { <f' b'>2~ <f' b'>2~ }
lo.17 = { c''2~     c''2~ }

up.18 = { <f' b'>2~ <f' b'>2~ }
lo.18 = { c''2~     c''2~ }

up.19 = { <f' b'>2~ <f' b'>2~ }
lo.19 = { c''2~     c''2~ }

up.20 = { <f' b'>2~ <f' b'>2~ }
lo.20 = { c''2~     c''2~ }

up.21 = { <f' b'>2~ <f' b'>2~ }
lo.21 = { c''2~     c''2~ }

up.22 = { <f' b'>2~ <f' b'>2~ }
lo.22 = { c''2~     c''2~ }

up.23 = { <f' b'>2~ <f' b'>2~ }
lo.23 = { c''2~     c''2~ }

up.24 = { <f' b'>2~ <f' b'>2 }
lo.24 = { c''2~     c''2 }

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
