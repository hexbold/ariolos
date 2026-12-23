\version "2.26.0"
\language "english"

\header { title = "tie" tagline = ##f }

mel.1 = { c''2~ c''4 r4 }
mel.2 = { <c'' e''>2~ <c'' e''>4 r4 }
mel.3 = { <c''~ e''>2 <c'' g''>2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
