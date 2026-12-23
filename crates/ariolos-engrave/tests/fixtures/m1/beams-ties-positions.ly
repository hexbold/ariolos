\version "2.26.0"
\language "english"

\header { title = "Ties at Every Height" tagline = ##f }

% A tie on every staff position from c' to a'', a chord with one tied member, ties after dots, a whole-note tie across a bar line.

mel.1 = { c'2~ c'2 }
mel.2 = { d'2~ d'2 }
mel.3 = { e'2~ e'2 }
mel.4 = { f'2~ f'2 }
mel.5 = { g'2~ g'2 }
mel.6 = { a'2~ a'2 }
mel.7 = { b'2~ b'2 }
mel.8 = { c''2~ c''2 }
mel.9 = { d''2~ d''2 }
mel.10 = { e''2~ e''2 }
mel.11 = { f''2~ f''2 }
mel.12 = { g''2~ g''2 }
mel.13 = { a''2~ a''2 }
mel.14 = { <c'' e''~ g''>2 <c'' e'' g''>2 }
mel.15 = { g'2.~ g'4 }
mel.16 = { d''4.~ d''8 c''4.~ c''8 }
mel.17 = { e''1~ }
mel.18 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 |
  \mel.10 | \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \mel.17 | \mel.18 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
