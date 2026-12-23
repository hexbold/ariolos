\version "2.26.0"
\language "english"

\header {
  title = "Initial Settings"
  tagline = ##f
}

vc.1 = { c4 e4 g2 }

cello = {
  \clef bass \key c \major \time 4/4
  \set Staff.midiInstrument = "cello"
  \vc.1 | \bar "|."
}

\score {
  \new Staff {
    \set Staff.instrumentName = "Cello"
    \cello
  }
  \layout {}
  \midi {}
}
