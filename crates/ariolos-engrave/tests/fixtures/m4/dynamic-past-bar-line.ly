\version "2.26.0"
\language "english"

\header { title = "A Dynamic Past Its Bar Line" tagline = ##f }

% A dynamic wider than the room after the last note of its bar (fffff) and the first dynamic
% of the next bar (fp) stand in one row: the bar gives the room (tests/rows.rs).

mel.1 = { c''4\ff c''4\fff c''4\ffff c''4\fffff }
mel.2 = { c''4\fp c''4\sf c''4\sfp c''4\sfz }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
