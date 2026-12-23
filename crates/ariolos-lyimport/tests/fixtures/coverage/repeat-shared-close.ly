% expect: repeat.bounds
% what: repeat:shared
\version "2.26.0"
\language "english"

\header { title = "repeat-shared-close" tagline = ##f }

% A repeat that closes where the repeat around it closes: one closing sign for both, and the
% MusicXML export keeps one count.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 3 { \mel.1 | \repeat volta 4 { \mel.2 | } } \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
