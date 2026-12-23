\version "2.26.0"
\language "english"

\header { title = "Additive Groupings" tagline = ##f }

% 3+3+2 over 8/8, then 2+2+3 over 7/8; groups set the beams.

mel.1 = { c'8 e'8 g'8 c''8 g'8 e'8 d'8 f'8 }
mel.2 = { e'8 g'8 c''8 e''8 c''8 g'8 f'8 d'8 }
mel.3 = { c'8 d'8 e'8 f'8 g'8 a'8 b'8 }
mel.4 = { c''8 g'8 e'8 c'8 c'4. }

mel = {
  \clef treble \key c \major \time 3,3,2 8/8
  \mel.1 | \mel.2 | \time 2,2,3 7/8 \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
