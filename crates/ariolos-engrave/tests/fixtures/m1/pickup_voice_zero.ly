\version "2.26.0"
\language "english"

\header { title = "Piano Pickup" tagline = ##f }

% A dotted-quarter pickup, silent in the left hand.

upper.0 = { g'8 a'8 b'8 }
lower.0 = { r4. }

upper.1 = { c''4 b'4 a'4 g'4 }
lower.1 = { c4   d4  e4  f4 }

upper = {
  \clef treble \key c \major \time 4/4 \partial 4.
  \upper.0 | \upper.1 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4 \partial 4.
  \lower.0 | \lower.1 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
