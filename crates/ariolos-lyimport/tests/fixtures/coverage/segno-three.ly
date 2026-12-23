% expect: music.unsupported
% what: segno:third
\version "2.26.0"
\language "english"

\header { title = "segno-three" tagline = ##f }

% Three segno signs at one bar line.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \segnoMark 3 \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
