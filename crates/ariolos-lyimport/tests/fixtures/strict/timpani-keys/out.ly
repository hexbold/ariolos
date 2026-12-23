\version "2.26.0"
\language "english"

\header {
  title = "Timpani"
  tagline = ##f
}

hn.1 = { c''2 g'2 }
tp.1 = { c4 r4 g,4 r4 }
hn.2 = { d''1 }
tp.2 = { d1 }

horn = { \clef treble \key c \major \time 4/4 \hn.1 | \key d \major \hn.2 | \bar "|." }
timpani = { \clef bass \time 4/4 \tp.1 | \tp.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Horn" shortInstrumentName = "Hn." midiInstrument = "french horn" } \horn
    \new Staff \with { instrumentName = "Timpani" shortInstrumentName = "Timp." midiInstrument = "timpani" } \timpani
  >>
  \layout {}
  \midi {}
}
