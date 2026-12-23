% expect: L3.text_only
% what: \repeat
\version "2.26.0"
\language "english"

\header { title = "repeat-percent-bar" tagline = ##f }

% A percent repeat inside a bar: the bar cannot be read note by note.

mel.1 = { \repeat percent 2 { c''4 d''4 } }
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
