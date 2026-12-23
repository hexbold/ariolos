\version "2.26.0"
\language "english"

\header { title = "Shorter Note in a Beam" tagline = ##f }

% Sixteenths at the end of an eighth beam.

mel.1 = { c''8 e''8 a'8 c''8 b'16 a'16 g'16 fs'16 }
mel.2 = { c''8 d''8 e''8 fs''16 g''16 a''2 }

mel = {
  \clef treble \key g \major \time 3/4
  \mel.1 | \time 4/4 \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
