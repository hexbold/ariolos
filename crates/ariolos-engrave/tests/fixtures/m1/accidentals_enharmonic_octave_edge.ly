\version "2.26.0"
\language "english"

\header { title = "Enharmonic Octave Edge" tagline = ##f }

% B sharp and C flat across the octave boundary; no sign prints.

mel.1 = { es''4 ds''8 cs''8 bs'4 cs''4 }
mel.2 = { ff''4 ef''8 cf''8 gf'4 af'4 }
mel.3 = { af'1 }

mel = {
  \clef treble \key cs \major \time 4/4
  \mel.1 | \bar "||" \key af \minor \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
