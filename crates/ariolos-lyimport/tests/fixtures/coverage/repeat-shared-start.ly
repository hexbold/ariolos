% expect: repeat.bounds
% what: repeat:shared
\version "2.26.0"
\language "english"

\header { title = "repeat-shared-start" tagline = ##f }

% A repeat that starts on the first bar of the repeat around it: one start sign would stand
% for both, and the playback and the MusicXML export read one repeat.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \repeat volta 3 { \mel.1 | } \mel.2 | } \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
