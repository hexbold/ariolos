% expect: music.unsupported
% what: stanza:music
\version "2.26.0"
\language "english"

\header { title = "set-stanza-music" tagline = ##f }

% A verse number in a music bar.

mel.1 = { \set stanza = "1." c''1 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
