\version "2.26.0"
\language "english"

\header { title = "Repeats Across Lines" tagline = ##f }

% Piano, sixteenths so the music fills several lines: repeat signs at line ends and starts, a repeat inside a line.

upper.1 = { c''16 d''16 e''16 f''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 }
lower.1 = { c4 g4 c4 g4 }
upper.2 = { e''16 f''16 g''16 a''16 b''16 a''16 g''16 f''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 }
lower.2 = { c4 e4 g4 c4 }
upper.3 = { c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 d''16 f''16 a''16 f''16 d''16 f''16 a''16 f''16 }
lower.3 = { a,4 e4 d4 a4 }
upper.4 = { b'16 d''16 g''16 d''16 b'16 d''16 g''16 d''16 c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 }
lower.4 = { g,4 d4 c4 g4 }
upper.5 = { c''16 d''16 e''16 f''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 }
lower.5 = { c4 g4 c4 g4 }
upper.6 = { e''16 f''16 g''16 a''16 b''16 a''16 g''16 f''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 }
lower.6 = { c4 e4 g4 c4 }
upper.7 = { c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 d''16 f''16 a''16 f''16 d''16 f''16 a''16 f''16 }
lower.7 = { a,4 e4 d4 a4 }
upper.8 = { b'16 d''16 g''16 d''16 b'16 d''16 g''16 d''16 c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 }
lower.8 = { g,4 d4 c4 g4 }
upper.9 = { c''16 d''16 e''16 f''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 }
lower.9 = { c4 g4 c4 g4 }
upper.10 = { e''16 f''16 g''16 a''16 b''16 a''16 g''16 f''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 }
lower.10 = { c4 e4 g4 c4 }
upper.11 = { c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 d''16 f''16 a''16 f''16 d''16 f''16 a''16 f''16 }
lower.11 = { a,4 e4 d4 a4 }
upper.12 = { b'16 d''16 g''16 d''16 b'16 d''16 g''16 d''16 c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 }
lower.12 = { g,4 d4 c4 g4 }
upper.13 = { c''16 d''16 e''16 f''16 g''16 f''16 e''16 d''16 c''16 d''16 e''16 f''16 g''16 a''16 g''16 f''16 }
lower.13 = { c4 g4 c4 g4 }
upper.14 = { e''16 f''16 g''16 a''16 b''16 a''16 g''16 f''16 e''16 f''16 g''16 a''16 g''16 f''16 e''16 d''16 }
lower.14 = { c4 e4 g4 c4 }
upper.15 = { c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 d''16 f''16 a''16 f''16 d''16 f''16 a''16 f''16 }
lower.15 = { a,4 e4 d4 a4 }
upper.16 = { b'16 d''16 g''16 d''16 b'16 d''16 g''16 d''16 c''16 e''16 g''16 e''16 c''16 e''16 g''16 e''16 }
lower.16 = { g,4 d4 c4 g4 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 |
  \repeat volta 2 { \upper.3 | \upper.4 | \upper.5 | \upper.6 | }
  \repeat volta 2 { \upper.7 | \upper.8 | \upper.9 | \upper.10 | }
  \upper.11 | \upper.12 |
  \repeat volta 2 { \upper.13 | \upper.14 | \upper.15 | }
  \upper.16 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 |
  \repeat volta 2 { \lower.3 | \lower.4 | \lower.5 | \lower.6 | }
  \repeat volta 2 { \lower.7 | \lower.8 | \lower.9 | \lower.10 | }
  \lower.11 | \lower.12 |
  \repeat volta 2 { \lower.13 | \lower.14 | \lower.15 | }
  \lower.16 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
