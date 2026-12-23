\version "2.26.0"
\language "english"
\header { title = "Bold italic" tagline = ##f }
% Bold italic text: \bold \italic and \italic \bold on one item, and on a group.
mel.1 = { c''2^\markup { \bold \italic "Lento" } c''2^\markup \italic \bold "Presto" }
mel.2 = { c''1_\markup { \bold \italic { molto rit. } } }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
