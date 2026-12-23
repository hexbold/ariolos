\version "2.26.0"
\language "english"

\header { title = "Repeat Alternatives" tagline = ##f }

% Two staves, identical repeats: first and second endings, then three passes with two endings.

upper.1 = { c''4 e''4 g''4 e''4 }
lower.1 = { c4 g4 e4 g4 }
upper.2 = { f''2 d''2 }
lower.2 = { f2 g2 }
upper.3 = { e''2 d''2 }
lower.3 = { g2 g,2 }
upper.4 = { c''1 }
lower.4 = { c1 }
upper.5 = { a'4 c''4 e''4 c''4 }
lower.5 = { a,4 e4 c4 e4 }
upper.6 = { d''4 f''4 a''4 f''4 }
lower.6 = { d4 a4 f4 a4 }
upper.7 = { g''2 b'2 }
lower.7 = { g,2 g2 }
upper.8 = { c''1 }
lower.8 = { c1 }
upper.9 = { e''2 g''2 }
lower.9 = { c2 e2 }
upper.10 = { c'''1 }
lower.10 = { c,1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 |
  \repeat volta 2 { \upper.2 | } \alternative { { \upper.3 | } { \upper.4 | } }
  \repeat volta 3 { \upper.5 | \upper.6 | } \alternative { { \upper.7 | } { \upper.8 | } }
  \upper.9 | \upper.10 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 |
  \repeat volta 2 { \lower.2 | } \alternative { { \lower.3 | } { \lower.4 | } }
  \repeat volta 3 { \lower.5 | \lower.6 | } \alternative { { \lower.7 | } { \lower.8 | } }
  \lower.9 | \lower.10 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
