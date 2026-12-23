\version "2.26.0"
\language "english"

\header {
  title = "Transposed Refrain"
  tagline = ##f
}

mel.1 = { g'4 a'4 b'4 c''4 }

mel.2 = { d''2 fs''2 }

mel.3 = { g''1 }

mel.4 = { af'4 bf'4 c''4 df''4 }

mel.5 = { ef''2 g''2 }

mel.6 = { af''1 }

melody = {
  \clef treble \key g \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \key af \major \mel.4 |
  \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
