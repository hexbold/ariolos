% expect: L1.syntax
% what: markup:runs
\version "2.26.0"
\language "english"
\header { title = "markup-style-alone" tagline = ##f }
% A style with no item after it to set.
mel.1 = { c''1^\markup { "dolce" \italic } }
mel.2 = { d''1 }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
