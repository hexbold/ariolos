% expect: music.unsupported
% what: time:form
\version "2.26.0"
\language "english"

\header { title = "time-denominator" tagline = ##f }

% A denominator that is no note value.

mel.1 = { c''2 }

mel = {
  \clef treble \key c \major \time 3/6
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
