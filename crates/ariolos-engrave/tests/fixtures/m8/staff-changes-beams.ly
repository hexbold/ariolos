\version "2.26.0"
\language "english"

\header { title = "staff-changes-beams" tagline = ##f }

upper.1 = { c''8 g'8 \change Staff = "lower" e8 c8 \change Staff = "upper" c''2 }
lower.1 = { s1 }

upper.2 = { \change Staff = "lower" c16 g16 \change Staff = "upper" e'16 c''16 e''16 c''16 g'16 \change Staff = "lower" e16 \change Staff = "upper" c''2 }
lower.2 = { c,2 r2 }

upper.3 = { c''2 \change Staff = "lower" b4 a4 \change Staff = "upper" }
lower.3 = { e4 e4 c,4 c,4 }

upper.4 = { c''2 \change Staff = "lower" c2 \change Staff = "upper" }
lower.4 = { R1 }

upper.5 = { s1 }
lower.5 = { c,8 g,8 e8 g8 \change Staff = "upper" c'8 e'8 g'8 c''8 \change Staff = "lower" }

upper.6 = { r2 \change Staff = "lower" e4 c4 \change Staff = "upper" }
lower.6 = { s1 }

upper.7 = { << { c''8 g'8 \change Staff = "lower" e8 c8 \change Staff = "upper" } \\ { e'2 } >> c''2 }
lower.7 = { c,2 c,2 }

upper.8 = { \tuplet 3/2 { c''8 g'8 \change Staff = "lower" e8 } \tuplet 3/2 { c8 \change Staff = "upper" g'8 c''8 } c''2 }
lower.8 = { s1 }

upper.9 = { c''8 \change Staff = "lower" e8 \change Staff = "upper" c''8 \change Staff = "lower" e8 \change Staff = "upper" d''8 \change Staff = "lower" f8 \change Staff = "upper" d''8 \change Staff = "lower" f8 \change Staff = "upper" }
lower.9 = { c,1 }

upper.10 = { c'8 b8 \change Staff = "lower" a8 g8 f8 e8 d8 c8 \change Staff = "upper" }
lower.10 = { s1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 |
  \upper.2 |
  \upper.3 |
  \upper.4 |
  \upper.5 |
  \upper.6 |
  \upper.7 |
  \upper.8 |
  \upper.9 |
  \upper.10 |
  \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 |
  \lower.2 |
  \lower.3 |
  \lower.4 |
  \lower.5 |
  \lower.6 |
  \lower.7 |
  \lower.8 |
  \lower.9 |
  \lower.10 |
  \bar "|."
}
\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {}
  \midi {}
}
