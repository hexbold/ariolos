\version "2.26.0"
\language "english"

\header {
  title = "Slurs in Voices"
  tagline = ##f
}

% The upper voice opens a second slur while its first is open; the lower voice's slur is its
% own.
rh.1 = { << { e''4( f''4 g''4 a''4) } \\ { c''2( b'2) } >> }

rh.2 = { c'''1 }

upper = { \clef treble \key c \major \time 4/4 \rh.1 | \rh.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \upper
  \layout {}
  \midi {}
}
