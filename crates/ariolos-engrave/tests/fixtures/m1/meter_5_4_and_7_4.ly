\version "2.26.0"
\language "english"

\header { title = "Five and Seven" tagline = ##f }

% 5/4 and 7/4 in bass clef; the whole-bar rests are R1*5/4 and R1..

mel.1 = { g8 g8 g8 g8 g4 g4 d8 d8 }
mel.2 = { g8 g8 g8 g8 g4 g4 d8 d8 }
mel.3 = { R1*5/4 }
mel.4 = { g8 a8 bf8 c'8 d'4 d'4 c'8 bf8 a4 g4 }
mel.5 = { R1.. }

mel = {
  \clef bass \key g \minor \time 5/4
  \mel.1 | \mel.2 | \mel.3 | \time 7/4 \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
