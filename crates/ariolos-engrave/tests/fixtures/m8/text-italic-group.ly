\version "2.26.0"
\language "english"
\header { title = "Italic group" tagline = ##f }
% An italic group in braces, and a group nested in it.
mel.1 = { c''1^\markup { \italic { molto espressivo } } }
mel.2 = { d''1_\markup { \italic { sempre { più } piano } } }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
