% expect: L1.syntax
% what: markup:scheme
\version "2.26.0"
\language "english"

\header { title = "markup-sharp-word" tagline = ##f }

% A key name with a sharp, unquoted inside markup.

mel.1 = { c''4^\markup { F# major } d''4 e''2 }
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
