\version "2.26.0"
\language "english"

\header { title = "Ties Of Crossed Voices A Second From A Chord At Line Ends" tagline = ##f }

% Crossed voices, both tied, the first voice tying a chord whose upper head stands a second
% below the second voice's note. Every bar but the last is tied over its bar line, so lines end
% on these ties. The d'' tie curves up and the chord's ties down, so neither half runs through
% the other voice's head beside it.

up.1 = { <g' c''>2~ <g' c''>2~ }
lo.1 = { d''2~      d''2~ }

up.2 = { <g' c''>2~ <g' c''>2~ }
lo.2 = { d''2~      d''2~ }

up.3 = { <g' c''>2~ <g' c''>2~ }
lo.3 = { d''2~      d''2~ }

up.4 = { <g' c''>2~ <g' c''>2~ }
lo.4 = { d''2~      d''2~ }

up.5 = { <g' c''>2~ <g' c''>2~ }
lo.5 = { d''2~      d''2~ }

up.6 = { <g' c''>2~ <g' c''>2~ }
lo.6 = { d''2~      d''2~ }

up.7 = { <g' c''>2~ <g' c''>2~ }
lo.7 = { d''2~      d''2~ }

up.8 = { <g' c''>2~ <g' c''>2~ }
lo.8 = { d''2~      d''2~ }

up.9 = { <g' c''>2~ <g' c''>2~ }
lo.9 = { d''2~      d''2~ }

up.10 = { <g' c''>2~ <g' c''>2~ }
lo.10 = { d''2~      d''2~ }

up.11 = { <g' c''>2~ <g' c''>2~ }
lo.11 = { d''2~      d''2~ }

up.12 = { <g' c''>2~ <g' c''>2~ }
lo.12 = { d''2~      d''2~ }

up.13 = { <g' c''>2~ <g' c''>2~ }
lo.13 = { d''2~      d''2~ }

up.14 = { <g' c''>2~ <g' c''>2~ }
lo.14 = { d''2~      d''2~ }

up.15 = { <g' c''>2~ <g' c''>2~ }
lo.15 = { d''2~      d''2~ }

up.16 = { <g' c''>2~ <g' c''>2~ }
lo.16 = { d''2~      d''2~ }

up.17 = { <g' c''>2~ <g' c''>2~ }
lo.17 = { d''2~      d''2~ }

up.18 = { <g' c''>2~ <g' c''>2~ }
lo.18 = { d''2~      d''2~ }

up.19 = { <g' c''>2~ <g' c''>2~ }
lo.19 = { d''2~      d''2~ }

up.20 = { <g' c''>2~ <g' c''>2~ }
lo.20 = { d''2~      d''2~ }

up.21 = { <g' c''>2~ <g' c''>2~ }
lo.21 = { d''2~      d''2~ }

up.22 = { <g' c''>2~ <g' c''>2~ }
lo.22 = { d''2~      d''2~ }

up.23 = { <g' c''>2~ <g' c''>2~ }
lo.23 = { d''2~      d''2~ }

up.24 = { <g' c''>2~ <g' c''>2 }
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
