% expect: repeat.alternative
% what: alternative:nested
\version "2.26.0"
\language "english"

\header { title = "repeat-endings-in-ending-deep" tagline = ##f }

% A repeat with endings inside a plain repeat inside the second ending of another: still
% inside that ending's bracket.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }
mel.5 = { g''1 }
mel.6 = { a''1 }
mel.7 = { b''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | } \alternative { { \mel.2 | } { \repeat volta 2 { \mel.3 | \repeat volta 2 { \mel.4 | } \alternative { { \mel.5 | } { \mel.6 | } } } } } \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
