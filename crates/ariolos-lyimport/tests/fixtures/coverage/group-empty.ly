% expect: file.score
% what: group:empty
\version "2.26.0"
\language "english"

\header { title = "group-empty" tagline = ##f }

% A staff group without a staff.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new StaffGroup << >>
    \new Staff \with { midiInstrument = "violin" } \mel
  >>
  \layout {}
  \midi {}
}
