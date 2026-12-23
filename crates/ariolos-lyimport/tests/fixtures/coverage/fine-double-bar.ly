% expect: mark.differs
% what: fine:bar
\version "2.26.0"
\language "english"

\header { title = "fine-double-bar" tagline = ##f }

% \fine with a double bar line at its bar line: \fine draws the final one, and an explicit
% \bar there would be the one the MusicXML export writes.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \fine \bar "||" \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
