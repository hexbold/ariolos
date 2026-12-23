\version "2.26.0"
\language "english"

\header { title = "A Tempo Text Wider Than The Line" tagline = ##f }

% A tempo text wider than its line from where it starts wraps onto as many lines as it needs
% and stays over its staff.

mel.1 = { c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8 }
mel.2 = { c'''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \tempo "Andante con moto, sempre cantabile e molto espressivo, ma senza rallentare, dolcissimo e legatissimo"
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
