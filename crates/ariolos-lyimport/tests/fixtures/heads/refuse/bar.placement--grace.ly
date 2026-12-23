\version "2.26.0"
\language "english"
\header { title = "Heads grace" tagline = ##f }
up.1   = { c'1 }
down.1 = { c1 }
up.2   = { \grace b8 c'2. }
down.2 = { \time 3/4 c2. }
up.3   = { \grace d'8 e'2. }
down.3 = { \bar "||" c2. }
up = { \clef treble \key c \major \time 4/4 \up.1 | \up.2 | \up.3 | }
down = { \clef bass \key c \major \time 4/4 \down.1 | \down.2 | \down.3 | }
\score {
  <<
    \new Staff \with { midiInstrument = "acoustic grand" } \up
    \new Staff \with { midiInstrument = "acoustic grand" } \down
  >>
  \layout { }
  \midi { }
}
