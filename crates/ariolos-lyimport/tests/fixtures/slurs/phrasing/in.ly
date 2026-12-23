\version "2.26.0"
\language "english"

\header {
  title = "Phrasing Slurs"
  tagline = ##f
}

% A phrasing slur opened inside an open one, and a slur inside the phrase: one of each kind
% at a time.
ob.1 = { c''4\( d''4( e''4) f''4\( }
ob.2 = { g''4 a''4 b''2\) }

oboe = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "oboe" } \oboe
  \layout {}
  \midi {}
}
