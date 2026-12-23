\version "2.26.0"
\language "english"

\header { title = "Chords" tagline = ##f }

% Four triads on a treble staff.

mel.1 = { <c' e' g'>4 <d' f' a'>4 <e' g' b'>4 <c' e' g'>4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
