% expect: mark.differs
% what: \fine
\version "2.26.0"
\language "english"

\header { title = "fine-twice" tagline = ##f }

% Two \fine at one bar line, one inside the repeat and one after it.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \mel.2 | \fine } \fine \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
