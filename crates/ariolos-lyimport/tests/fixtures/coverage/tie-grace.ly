% expect: music.tie
% what: tie:grace
\version "2.26.0"
\language "english"

\header { title = "tie-grace" tagline = ##f }

% A grace note tied to its main note.

mel.1 = { \grace { c''8~ } c''4 d''4 e''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
