\version "2.26.0"
\language "english"

\header { title = "A Lone Bar's Texts Wider Than The Line" tagline = ##f }

% Bar 1 holds four long texts, wider in one row than the line: the bar gives up the room for
% one row, and the texts stand in as many rows as they need, inside the line.

fl.1 = { c''4_\markup { \italic "dolce e molto espressivo" } d''4_\markup { \italic "dolce e molto espressivo" } e''4_\markup { \italic "dolce e molto espressivo" } f''4_\markup { \italic "dolce e molto espressivo" } }
fl.2 = { c''1 }
fl.3 = { c''1 }

flPart = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flPart
  \layout {}
  \midi {}
}
