\version "2.26.0"
\language "english"

\header { title = "staff-changes-marks" tagline = ##f }

upper.1 = { c''2( \change Staff = "lower" c2) \change Staff = "upper" }
lower.1 = { s1 }

upper.2 = { c''8( g'8 \change Staff = "lower" e8 c8 \change Staff = "upper" c''2) }
lower.2 = { s1 }

upper.3 = { \change Staff = "lower" c4( e4 \change Staff = "upper" g'4 c''4) }
lower.3 = { c,1 }

upper.4 = { c''4\p\< \change Staff = "lower" c4 g4\f \change Staff = "upper" c''4 }
lower.4 = { s1 }

upper.5 = { c''4\glissando \change Staff = "lower" c4 g4\glissando \change Staff = "upper" c''4 }
lower.5 = { s1 }

upper.6 = { \acciaccatura { d''8 } \change Staff = "lower" g2 \change Staff = "upper" \grace { d''16 } c''2 }
lower.6 = { s1 }

upper.7 = { c''2-> \change Staff = "lower" c4-. g4\fermata \change Staff = "upper" }
lower.7 = { c,4 c,4 c,4 c,4 }

upper.8 = { cs''4 \change Staff = "lower" cs4 fs4 \change Staff = "upper" fs'4 }
lower.8 = { s2 fs4 f4 }

upper.9 = { \change Staff = "lower" << { g4 \change Staff = "upper" c''4 } \\ { c2 } >> e2 \change Staff = "upper" }
lower.9 = { s1 }

upper.10 = { c''2 \change Staff = "lower" c2~ \change Staff = "upper" }
lower.10 = { R1 }

upper.11 = { \change Staff = "lower" c2 \change Staff = "upper" c''2 }
lower.11 = { R1 }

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
  \upper.11 |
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
  \lower.11 |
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
