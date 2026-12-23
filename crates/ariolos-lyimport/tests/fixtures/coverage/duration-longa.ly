% expect: music.unsupported
% what: \longa
\version "2.26.0"
\language "english"

\header { title = "duration-longa" tagline = ##f }

% A longa.

mel.1 = { c''\longa }

mel = {
  \clef treble \key c \major \time 16/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
