\version "2.26.0"
\language "english"

\header { title = "Chord Seconds and Split Accidentals" tagline = ##f }

% Clusters with accidentals on a displaced head.

mel.1 = { <c' ef' g' bf'>4 <e' fs' g'>4 <ef' e'! g'>4 <c' c''>4 }
mel.2 = { <fs' gf'>2 <f' a' c''>2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
