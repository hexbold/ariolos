\version "2.24.0"
\language "english"

\header {
  title = "Unfolded"
  tagline = ##f
}

ob.1 = { c''2 e''2 }
ob.2 = { d''1 }
ob.3 = { c''1 }

oboe = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \ob.1 | \ob.2 | }
  \ob.3 |
  \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Oboe" midiInstrument = "oboe" } \oboe
  \layout { }
}

\score {
  \unfoldRepeats \new Staff \with { midiInstrument = "oboe" } \oboe
  \midi { }
}
