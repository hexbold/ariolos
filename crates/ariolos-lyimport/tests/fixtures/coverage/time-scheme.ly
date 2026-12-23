% expect: music.unsupported
% what: time:form
\version "2.26.0"
\language "english"

\header { title = "time-scheme" tagline = ##f }

% Beat groups as a Scheme list.

mel.1 = { c''2.. }

mel = {
  \clef treble \key c \major \time #'(2 2 3) 7/8
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
