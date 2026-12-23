\version "2.26.0"
\language "english"

\header {
  title = "Pickup Inside"
  tagline = ##f
}

% the whole tune in one bar variable
mel.0 = { d''4 }

mel.1 = { g''2. }

mel.2 = { a''2 g''4 }

melody = { \clef treble \key g \major \time 3/4 \partial 4 \mel.0 | \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
