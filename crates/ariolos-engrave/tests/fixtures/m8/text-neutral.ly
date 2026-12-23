\version "2.26.0"
\language "english"
\header { title = "Neutral text" tagline = ##f }
% A text without a side stands above, plain or as markup, also an italic one.
mel.1 = { c''4-"pizz." c''4 c''4-\markup { "arco" } c''4 }
mel.2 = { c''2-\markup { \italic "dolce" } c''2 }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
