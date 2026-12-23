% expect: mark.differs
% what: \jump
\version "2.26.0"
\language "english"

\header { title = "marks-differ-streams" tagline = ##f }

% The second stream writes another jump than the first at one bar line.

mel.1 = { c''1 }
low.1 = { c'1 }
mel.2 = { d''1 }
low.2 = { d'1 }
mel.3 = { e''1 }
low.3 = { e'1 }
mel.4 = { f''1 }
low.4 = { f'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \jump "D.C." \mel.3 | \mel.4 | \bar "|."
}
low = {
  \clef treble \key c \major \time 4/4
  \low.1 | \low.2 | \jump "D.S." \low.3 | \low.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \mel
    \new Staff \with { midiInstrument = "viola" } \low
  >>
  \layout {}
  \midi {}
}
