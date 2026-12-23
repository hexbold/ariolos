% expect: L1.syntax
% what: barcheck:bar
\version "2.26.0"
\language "english"

\header { title = "barcheck-in-bar" tagline = ##f }

% A bar check inside a bar.

mel.1 = { c''2 | d''2 }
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
