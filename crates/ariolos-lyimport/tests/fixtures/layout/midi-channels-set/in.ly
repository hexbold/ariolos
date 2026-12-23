\version "2.26.0"
\language "english"

\header {
  title = "Shared Channels Set"
  tagline = ##f
}

vlnA.1 = { e''4 d''4 c''2 }
vlnB.1 = { c''4 b'4 g'2 }

violinOne = { \set Score.midiChannelMapping = #'instrument \clef treble \key c \major \time 4/4 \vlnA.1 | \bar "|." }
violinTwo = { \clef treble \key c \major \time 4/4 \vlnB.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Violin I" shortInstrumentName = "Vln. I" midiInstrument = "violin" } \violinOne
    \new Staff \with { instrumentName = "Violin II" shortInstrumentName = "Vln. II" midiInstrument = "violin" } \violinTwo
  >>
  \layout {}
  \midi {}
}
