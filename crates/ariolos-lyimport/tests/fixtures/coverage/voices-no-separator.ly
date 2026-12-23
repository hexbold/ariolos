% expect: L1.syntax
% what: poly:separator
\version "2.26.0"
\language "english"

\header { title = "voices-no-separator" tagline = ##f }

% Voices of a bar without \\ between them.

mel.1 = { << { c''1 } { a'1 } >> }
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
