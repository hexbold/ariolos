\version "2.26.0"
\language "english"

\header {
  title = "Pickup Helpers"
  tagline = ##f
}

% The upbeat
upper.0 = { g'4 }
lower.0 = { r4  }

upper.1 = { c''2 e''2 }
lower.1 = { c2   g,2  }

upper.2 = { d''1 }
lower.2 = { g,1  }

upper = { \clef treble \key c \major \time 4/4 \partial 4 \upper.0 | \upper.1 | \upper.2 | \bar "|." }

lower = { \clef bass \key c \major \time 4/4 \partial 4 \lower.0 | \lower.1 | \lower.2 | \bar "|." }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
