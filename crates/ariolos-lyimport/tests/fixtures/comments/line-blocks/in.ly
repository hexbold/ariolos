\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }
melody = {
  \clef treble \key c \major \time 4/4
  c''4 d'' e'' f'' | %{ rising %}
  g''1 | %{ held %}
  a''4 g'' f'' e'' |
  d''1 |
}
\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout { }
  \midi { }
}
