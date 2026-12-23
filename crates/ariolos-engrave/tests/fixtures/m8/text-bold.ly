\version "2.26.0"
\language "english"
\header { title = "Bold text" tagline = ##f }
% Bold texts: in braces, without braces, a bold group of words, below the staff.
mel.1 = { c''2^\markup { \bold "Solo" } c''2^\markup \bold "Tutti" }
mel.2 = { c''2^\markup \bold { con sord. } c''2_\markup { \bold "Coda" } }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
