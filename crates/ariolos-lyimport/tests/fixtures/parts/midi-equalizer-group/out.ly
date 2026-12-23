\version "2.26.0"
\language "english"

\header {
  title = "Group Name"
  tagline = ##f
}

vn.1 = { c''4\p d''4 e''4\ff f''4 }
vb.1 = { c'4\p  d'4  e'4\ff  f'4  }

vn = { \clef treble \key c \major \time 4/4 \vn.1 | }

vb = { \clef treble \key c \major \time 4/4 \vb.1 | }

\score {
  \new StaffGroup \with { instrumentName = "violin" } <<
    \new Staff \with { midiInstrument = "acoustic grand" } \vn
    \new Staff \with { midiInstrument = "acoustic grand" } \vb
  >>
  \layout {}
  \midi {}
}
