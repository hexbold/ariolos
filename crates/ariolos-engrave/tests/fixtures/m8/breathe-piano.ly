\version "2.26.0"
\language "english"

\header { title = "breathepiano" tagline = ##f }

upper.1 = { e''4 f''4 g''2 \breathe }
lower.1 = { c4 d4 e4 \breathe f4 }

upper.2 = { <c'' e''>2 \breathe <d'' f''>2 }
lower.2 = { g,2 \caesura b,2 }

upper.3 = { c''1 }
lower.3 = { c1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \bar "|."
}

lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \bar "|."
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
