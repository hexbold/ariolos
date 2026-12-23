\version "2.26.0"
\language "english"

\header { title = "Duplets" tagline = ##f }

% Duplets and quadruplets in 6/8, a quarter-note triplet with a chord, sixteenth triplets.

mel.1 = { \tuplet 2/3 { c''8 d''8 } e''8 f''8 g''8 }
mel.2 = { \tuplet 4/3 { a''8 g''8 f''8 e''8 } d''4. }
mel.3 = { \tuplet 2/3 { c''4 e''4 } }
mel.4 = { \tuplet 3/2 { e''16 f''16 g''16 } \tuplet 3/2 { a''16 g''16 f''16 } \tuplet 3/2 { <c'' e''>4 d''4 e''4 } }
mel.5 = { c''2. }

mel = {
  \clef treble \key c \major \time 6/8
  \mel.1 | \mel.2 | \mel.3 | \time 3/4 \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "clarinet" } \mel
  \layout {}
  \midi {}
}
