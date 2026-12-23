\version "2.26.0"
\language "english"

\header { title = "Clefs to come" tagline = ##f }

% The clefs wave E4 draws.
mel.1 = { c'1 }
mel.2 = { c'1 }
mel.3 = { c'1 }
mel.4 = { c'1 }
mel.5 = { c'1 }
mel.6 = { c'1 }
mel.7 = { c'1 }
mel.8 = { c'1 }

mel = {
  \clef soprano \key c \major \time 4/4
  \mel.1 | \clef mezzosoprano \mel.2 | \clef baritone \mel.3 | \clef varbaritone \mel.4 | \clef subbass \mel.5 | \clef french \mel.6 | \clef "treble^8" \mel.7 | \clef "bass^8" \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
