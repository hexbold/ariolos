% expect: staff.context
% what: context:nested
\version "2.26.0"
\language "english"

\header { title = "context-voice-in-voice" tagline = ##f }

% A voice inside a voice.

mel.1 = { c''1 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \new Voice \new Voice \mel
  \layout {}
  \midi {}
}
