\version "2.26.0"
\language "english"

\header { title = "Octave Clefs" tagline = ##f }

% The clefs treble_8 then bass_8; the 8 below the clef.

mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { c4 d4 e4 f4 }

mel = {
  \clef "treble_8" \key c \major \time 4/4
  \mel.1 | \clef "bass_8" \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
