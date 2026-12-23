% expect: drummode
% what: drums:pitched_staff
\version "2.26.0"
\language "english"

\header { title = "drum-on-pitched-staff" tagline = ##f }

% Drum bars on a pitched staff.

dr.1 = \drummode { bd4 sn4 bd4 sn4 }
dr.2 = \drummode { bd1 }

drumsPart = {
  \clef treble \key c \major \time 4/4
  \dr.1 | \dr.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \drumsPart
  \layout {}
  \midi {}
}
