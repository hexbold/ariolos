% expect: repeat.bounds
% what: repeat:shared
\version "2.26.0"
\language "english"

\header { title = "repeat-shared-close-lone-ending" tagline = ##f }

% A repeat with a lone ending, which closes with the repeat sign, at the end of the repeat
% around it: one closing sign for both.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \repeat volta 2 { \mel.2 | } \alternative { { \mel.3 | } } } \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
