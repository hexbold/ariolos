\version "2.26.0"
\language "english"

\header { title = "Whole-Bar Rests in Every Meter" tagline = ##f }

% One R per bar in 14 meters; always centred in the bar, one glyph of a whole rest.

mel.1 = { R1 }
mel.2 = { R2. }
mel.3 = { R2 }
mel.4 = { R1 }
mel.5 = { R4. }
mel.6 = { R2. }
mel.7 = { R1*9/8 }
mel.8 = { R1. }
mel.9 = { R1*5/8 }
mel.10 = { R2.. }
mel.11 = { R1*5/4 }
mel.12 = { R1.. }
mel.13 = { R1. }
mel.14 = { R1. }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \time 3/4 \mel.2 | \time 2/4 \mel.3 | \time 2/2 \mel.4 | \time 3/8 \mel.5 |
  \time 6/8 \mel.6 | \time 9/8 \mel.7 | \time 12/8 \mel.8 | \time 5/8 \mel.9 |
  \time 7/8 \mel.10 | \time 5/4 \mel.11 | \time 7/4 \mel.12 | \time 6/4 \mel.13 |
  \time 3/2 \mel.14 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
