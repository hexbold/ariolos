% expect: music.unsupported
% what: finger:form
\version "2.26.0"
\language "english"

\header { title = "fingering-text" tagline = ##f }

% A fingering that is no digit.

mel.1 = { c''1\finger "p" }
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
