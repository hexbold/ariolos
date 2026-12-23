% expect: music.unsupported
% what: \melisma
\version "2.26.0"
\language "english"

\header { title = "melisma-command" tagline = ##f }

% Melisma commands in a bar.

mel.1 = { c''2 \melisma d''4 e''4 \melismaEnd }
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
