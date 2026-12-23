% expect: staff.context
% what: RhythmicStaff
\version "2.26.0"
\language "english"

\header { title = "context-rhythmic" tagline = ##f }

% A one-line rhythm staff.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new RhythmicStaff \with { midiInstrument = "woodblock" } \mel
  \layout {}
  \midi {}
}
