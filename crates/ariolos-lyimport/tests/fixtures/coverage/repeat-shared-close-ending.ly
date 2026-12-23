% expect: repeat.bounds
% what: repeat:shared
\version "2.26.0"
\language "english"

\header { title = "repeat-shared-close-ending" tagline = ##f }

% A repeat that closes at the end of the first ending, where the repeat around it closes.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }
mel.5 = { g''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | } \alternative { { \mel.2 | \repeat volta 3 { \mel.3 | } } { \mel.4 | } } \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
