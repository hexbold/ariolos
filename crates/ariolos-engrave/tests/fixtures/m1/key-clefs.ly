\version "2.26.0"
\language "english"

\header { title = "Signatures in Every Clef" tagline = ##f }

% Seven sharps, then seven flats in six clefs: the pattern of accidentals on the staff depends on the clef.

mel.1 = { cs''1 }
mel.2 = { cs1 }
mel.3 = { cs'1 }
mel.4 = { cs1 }
mel.5 = { cs'1 }
mel.6 = { cs,1 }
mel.7 = { cf''1 }
mel.8 = { cf1 }
mel.9 = { cf'1 }
mel.10 = { cf1 }
mel.11 = { cf'1 }
mel.12 = { cf,1 }

mel = {
  \clef treble \key cs \major \time 4/4
  \mel.1 | \bar "||" \clef bass \key cs \major \mel.2 | \bar "||"
  \clef alto \key cs \major \mel.3 | \bar "||" \clef tenor \key cs \major \mel.4 | \bar "||"
  \clef "treble_8" \key cs \major \mel.5 | \bar "||"
  \clef "bass_8" \key cs \major \mel.6 | \bar "||"
  \clef treble \key cf \major \mel.7 | \bar "||" \clef bass \key cf \major \mel.8 | \bar "||"
  \clef alto \key cf \major \mel.9 | \bar "||" \clef tenor \key cf \major \mel.10 | \bar "||"
  \clef "treble_8" \key cf \major \mel.11 | \bar "||" \clef "bass_8" \key cf \major \mel.12 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
