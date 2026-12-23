\version "2.26.0"
\language "english"
\header { title = "Line" tagline = ##f }
% The \line command around a group of items.
mel.1 = { c''1^\markup \line { \bold "Allegro" \italic "con brio" } }
mel.2 = { d''1_\markup { \italic \line { sempre legato } } }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
