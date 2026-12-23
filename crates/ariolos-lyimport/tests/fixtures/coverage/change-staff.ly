% expect: staff.change
% what: change:staves
\version "2.26.0"
\language "english"

\header { title = "change-staff" tagline = ##f }

% A note moved to a staff that is not there.

mel.1 = { c''2 \change Staff = "lower" c'2 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
