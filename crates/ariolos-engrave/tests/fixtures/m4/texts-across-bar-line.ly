\version "2.26.0"
\language "english"

\header { title = "Texts Across A Bar Line" tagline = ##f }

% The texts of neighbouring notes on two sides of a bar line stand in one row, at their notes:
% the bar gives the room, as it does inside a measure (tests/rows.rs).

mel.1 = { c''2^"col legno battuto" }
mel.2 = { c''2^"sul ponticello" }
mel.3 = { c''2^"ordinario" }
mel.4 = { c''2^"sul tasto" }
mel.5 = { c''2^"flautando" }
mel.6 = { c''2^"pizzicato" }

mel = {
  \clef treble \key c \major \time 2/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
