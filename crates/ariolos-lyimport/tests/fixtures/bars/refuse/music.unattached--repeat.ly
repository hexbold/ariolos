\version "2.26.0"
\language "english"

\header { title = "Dynamic Before A Repeat" tagline = ##f }

melody = {
  \clef treble \key c \major \time 4/4
  c''4 b'4 a'4 g'4 |
  \ff \repeat volta 2 { c''2 a'2 } |
  -> \grace { d''16 } c''2 \p \acciaccatura d''8 c''2 |
  \mf \tuplet 3/2 { c''8 d'' e'' } f''4 g''2 |
  { a'2 a'2 | \pp } c''1 |
  \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } \melody
  \layout {}
  \midi {}
}
