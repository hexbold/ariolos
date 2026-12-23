% expect: L1.syntax
% what: text:cresc
\version "2.26.0"
\language "english"

\header { title = "text-cresc" tagline = ##f }

% "cresc." written as text.

mel.1 = { c''4^"cresc." d''4 e''2 }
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
