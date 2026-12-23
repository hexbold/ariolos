\version "2.26.0"
\language "english"

\header {
  title = "Triplets Across Bar Lines"
  tagline = ##f
}

% bars 1-2: one triplet run over the bar line
mel.1 = { \tuplet 3/2 4 { c''8 d''8 e''8 f''8 g''8 a''8 b''8 a''8 g''8 f''8 e''8 d''8 } }

mel.2 = { \tuplet 3/2 4 { c''8 d''8 e''8 f''8 g''8 a''8 } b''2 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
