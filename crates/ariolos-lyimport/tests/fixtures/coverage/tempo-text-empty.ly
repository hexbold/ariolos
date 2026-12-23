% expect: music.unsupported
% what: tempo:form
\version "2.26.0"
\language "english"

\header { title = "tempo-text-empty" tagline = ##f }

% A tempo text alone that holds no word.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo " "
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
