\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

melody = {
  \clef treble \key c \major \time 4/4
  c''8 d'' e'' f'' g'' a'' b'' c''' | % rising eighths
  d''' c''' b'' a'' g'' f'' e'' d'' | % falling eighths
  c''1 | % home
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
