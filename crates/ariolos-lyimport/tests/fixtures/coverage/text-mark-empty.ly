% expect: mark.markup
% what: mark:text
\version "2.26.0"
\language "english"

\header { title = "text-mark-empty" tagline = ##f }

% A text mark without a word.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \textMark "" \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
