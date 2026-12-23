% expect: music.unsupported
% what: \maxima
\version "2.26.0"
\language "english"

\header { title = "duration-maxima" tagline = ##f }

% A maxima.

mel.1 = { c''\maxima }

mel = {
  \clef treble \key c \major \time 32/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
