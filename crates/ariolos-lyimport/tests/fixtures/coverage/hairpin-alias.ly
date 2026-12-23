% expect: L1.syntax
% what: \cr
\version "2.26.0"
\language "english"

\header { title = "hairpin-alias" tagline = ##f }

% A hairpin written with its alias.

mel.1 = { c''4\cr d''4 e''2\! }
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
