\version "2.26.0"
\language "english"

\header { title = "Sarabande Meters" tagline = ##f }

% 3/2, then 6/4.

mel.1 = { d''2 f''2. e''8 d''8 }
mel.2 = { e''8 d''8 cs''8 d''8 e''2 a'2 }
mel.3 = { f'8 g'8 a'8 bf'8 a'8 g'8 f'4 e'4 d'4 }
mel.4 = { d'1. }

mel = {
  \clef treble \key d \minor \time 3/2
  \mel.1 | \mel.2 | \time 6/4 \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
