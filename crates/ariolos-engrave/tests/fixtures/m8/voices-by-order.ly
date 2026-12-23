\version "2.26.0"
\language "english"
\header { title = "Voice roles by staff order" tagline = ##f }

low.1 = { e'2 g'2 }
mid.1 = { b'2 d''2 }
high.1 = { f''2 a''2 }
low.2 = { s1 }
mid.2 = { c''1 }
high.2 = { g''1 }

lower = { \clef treble \key c \major \time 4/4 \low.1 | \low.2 | \bar "|." }
middle = { \clef treble \key c \major \time 4/4 \mid.1 | \mid.2 | \bar "|." }
upper = { \clef treble \key c \major \time 4/4 \high.1 | \high.2 | \bar "|." }
\score {
  \new Staff \with { midiInstrument = "choir aahs" } <<
    \new Voice = "upper" \upper
    \new Voice = "lower" \lower
    \new Voice = "middle" \middle
  >>
  \layout {}
  \midi {}
}
