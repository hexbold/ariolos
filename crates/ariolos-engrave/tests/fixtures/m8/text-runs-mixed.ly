\version "2.26.0"
\language "english"
\header { title = "Mixed runs" tagline = ##f }
% Several runs in one text: bold then italic above, italic then upright and bold after a dynamic below.
mel.1 = { c''2^\markup { \bold "Solo" \italic "dolce" } c''2 }
mel.2 = { c''2\p_\markup { \italic "dolce" e \bold "legato" } c''2 }
mel.3 = { c''1^\markup { \bold { "Tutti" \italic "div." } "a 2" } }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
