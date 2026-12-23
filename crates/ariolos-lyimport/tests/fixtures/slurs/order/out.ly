\version "2.26.0"
\language "english"

\header {
  title = "Slur Order"
  tagline = ##f
}

% `()` on one note: LilyPond ends the open slur there and starts the next.
cl.1 = { c''4( d''4)( e''2) }

cl.2 = { f''4( g''4\p)( a''2) }

clarinet = { \clef treble \key c \major \time 4/4 \cl.1 | \cl.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "clarinet" } \clarinet
  \layout {}
  \midi {}
}
