% expect: music.unsupported
% what: \startTextSpan
\version "2.26.0"
\language "english"

\header { title = "tspan" tagline = ##f }

mel.1 = { c''2\startTextSpan d''2\stopTextSpan }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
