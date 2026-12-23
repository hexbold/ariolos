% expect: mark.differs
% what: \fine
\version "2.26.0"
\language "english"

\header { title = "marks-only-second-stream" tagline = ##f }

% Only the second stream writes \fine.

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
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}
low = {
  \clef treble \key c \major \time 4/4
  \low.1 | \low.2 | \fine \low.3 | \low.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \mel
    \new Staff \with { midiInstrument = "viola" } \low
  >>
  \layout {}
  \midi {}
}
