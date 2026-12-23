\version "2.26.0"
\language "english"

\header {
  title = "Kit Piano"
  tagline = ##f
}

up.1 = { c''4 d''4 e''4 f''4 }
lo.1 = { c2 g,2 }

upper = { \clef treble \key c \major \time 4/4 \up.1 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lo.1 | \bar "|." }

\score {
  \new PianoStaff \with { midiInstrument = "jazz kit" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
