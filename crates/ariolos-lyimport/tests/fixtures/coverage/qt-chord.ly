% expect: music.unsupported
% what: eqf
\version "2.26.0"
\language "english"

\header { title = "qt-chord" tagline = ##f }

% A quarter tone as a chord member.

mel.1 = { <c'' eqf'' g''>2 c''2 }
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
