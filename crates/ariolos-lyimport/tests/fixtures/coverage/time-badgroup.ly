% expect: music.unsupported
% what: time:form
\version "2.26.0"
\language "english"

\header { title = "time-badgroup" tagline = ##f }

% Beat groups that do not add up to the numerator.

mel.1 = { c''2.. }

mel = {
  \clef treble \key c \major \time 2,2,2 7/8
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
