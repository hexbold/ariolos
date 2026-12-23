\version "2.26.0"
\language "english"

\header { title = "Automatic Staff Changes" tagline = ##f }

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff = "up" { \time 4/4 \autoChange { c4 d'4 e4 f'4 | g1 | } }
    \new Staff = "down" { \clef bass \time 4/4 s1 | s1 | }
  >>
  \layout {}
  \midi {}
}
