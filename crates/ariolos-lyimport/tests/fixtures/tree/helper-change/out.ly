\version "2.26.0"
\language "english"

\header {
  title = "Cross-Staff Helper"
  tagline = ##f
}

upper.1 = { c'4 \change Staff = "lower" g4 c4 e4 \change Staff = "upper" }
lower.1 = { c1                                                           }

upper = { \clef treble \key c \major \time 4/4 \upper.1 | \bar "|." }

lower = { \clef bass \key c \major \time 4/4 \lower.1 | \bar "|." }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout {}
  \midi {}
}
