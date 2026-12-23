\version "2.26.0"
\language "english"

\header { title = "A Tie in Every Bar" tagline = ##f }

% Each bar ends in a tied note; some ties cross a line break and must be drawn in two pieces.

mel.1 = { g'4 a'4 g'4 b'4~ }
mel.2 = { b'4 g'4 e'4 c'4~ }
mel.3 = { c'4 d'4 c'4 c'4~ }
mel.4 = { c'4 c'4 c'4 e'4~ }
mel.5 = { e'4 g'4 e'4 d'4~ }
mel.6 = { d'4 c'4 e'4 c'4~ }
mel.7 = { c'4 c'4 c'4 c'4~ }
mel.8 = { c'4 e'4 c'4 c'4~ }
mel.9 = { c'4 c'4 c'4 d'4~ }
mel.10 = { d'4 f'4 e'4 c'4~ }
mel.11 = { c'4 d'4 c'4 c'4~ }
mel.12 = { c'4 c'4 d'4 c'4~ }
mel.13 = { c'4 c'4 c'4 c'4~ }
mel.14 = { c'4 e'4 g'4 a'4~ }
mel.15 = { a'4 c''4 d''4 d''4~ }
mel.16 = { d''4 d''4 c''4 b'4~ }
mel.17 = { b'4 a'4 f'4 g'4~ }
mel.18 = { g'4 b'4 c''4 d''4~ }
mel.19 = { d''4 d''4 b'4 g'4~ }
mel.20 = { g'4 b'4 a'4 b'4~ }
mel.21 = { b'4 a'4 c''4 d''4~ }
mel.22 = { d''4 b'4 g'4 a'4~ }
mel.23 = { a'4 b'4 c''4 d''4~ }
mel.24 = { d''4 d''4 b'4 g'4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \mel.17 | \mel.18 | \mel.19 |
  \mel.20 | \mel.21 | \mel.22 | \mel.23 | \mel.24 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
