\version "2.26.0"
\language "english"

\header { title = "Tie Directions" tagline = ##f }

% Ties curve away from the stem: below for stem up, above for stem down; chords, partial ties, ties over bar lines.

mel.1 = { g'2~ g'2 }
mel.2 = { d''2~ d''2 }
mel.3 = { b'2~ b'4~ b'4 }
mel.4 = { g'4~ g'4 d''4~ d''4 }
mel.5 = { <g' b' d''>2~ <g' b' d''>2 }
mel.6 = { <c' e' g'>2~ <c' e' g'>2 }
mel.7 = { <g' b'~ d''>2 <g' b' d''>2 }
mel.8 = { c''1~ }
mel.9 = { c''1 }
mel.10 = { e'1~ }
mel.11 = { e'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
