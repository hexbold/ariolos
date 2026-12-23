% expect: music.unsupported
% what: *3/2
\version "2.26.0"
\language "english"

\header { title = "scale-chord" tagline = ##f }

% A chord with a duration factor.

mel.1 = { <c'' e''>4*3/2 d''8 e''2 }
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
