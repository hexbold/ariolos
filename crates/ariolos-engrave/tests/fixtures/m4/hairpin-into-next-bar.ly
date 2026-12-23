\version "2.26.0"
\language "english"

\header { title = "Hairpin into the Next Bar" tagline = ##f }

% A hairpin from the last event of a narrow bar to the dynamic on the next bar's first note:
% from a whole-bar rest (bar 2) and from a short last note (bar 4). The hairpin keeps its
% least length, ends before the dynamic, and the three stand on one row.

fl.1 = { g'4 af''16 af''16 }
fl.2 = { R4.\fff\> }
fl.3 = { af'8\fff f''4 }
fl.4 = { bf'4 bf'16 c''16\p\< }
fl.5 = { af'8\ff f''4 }
fl.6 = { bf'4. }

flute = {
  \clef treble \key ef \major \time 3/8
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
