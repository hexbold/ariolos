\version "2.26.0"
\language "english"

\header {
  title = "Late Posts In Nested Music"
  tagline = ##f
}

melody.1 = { c''4 b'4 a'4 g'4 }

melody.2 = { c''2\ff a'2 }

melody.3 = { \grace { d''16-> } c''2\p \acciaccatura { d''8 } c''2 }

melody.4 = { \tuplet 3/2 { c''8\mf d''8 e''8 } f''4 g''2 }

melody.5 = { a'2 a'2 }

melody.6 = { c''1\pp }

melody = {
  \clef treble \key c \major \time 4/4
  \melody.1 | \melody.2 | \melody.3 | \melody.4 |
  \melody.5 | \melody.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } \melody
  \layout {}
  \midi {}
}
