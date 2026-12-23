% expect: mark.differs
% what: mark:one
\version "2.26.0"
\language "english"

\header { title = "mark-and-label" tagline = ##f }

% A rehearsal mark and a section label at one bar line: the head takes one or the other.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mark \default \sectionLabel "Verse" \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
