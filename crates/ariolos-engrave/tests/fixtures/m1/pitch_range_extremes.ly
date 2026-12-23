\version "2.26.0"
\language "english"

\header { title = "Pitch Range Extremes" tagline = ##f }

% The keyboard from A0 to C8, many ledger lines.

upper.1 = { c''''1 }
lower.1 = { a,,,1 }

upper.2 = { a''''1 }
lower.2 = { c,,1 }

upper.3 = { c'''''1 }
lower.3 = { e,,1 }

upper.4 = { c''''1 }
lower.4 = { c,1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
