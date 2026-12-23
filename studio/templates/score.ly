\version "2.26.0"
\language "english"

\header {
  title = "Piano"
  tagline = ##f
}

upper.1 = { e'4\p( g'8 a'8 c''4 b'8 a'8) }
lower.1 = { c4 g4 <c' e'>2 }

upper.2 = { g'4( e'8 d'8 f'2) }
lower.2 = { a,4 e4 <a c'>2 }

upper.3 = { d'4( f'8 a'8 g'4 b'4) }
lower.3 = { f,4 c4 g,4 <d f>4 }

upper.4 = { c''2( g'4 e'4) }
lower.4 = { <c, g, c>1 }

upper = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 92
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
