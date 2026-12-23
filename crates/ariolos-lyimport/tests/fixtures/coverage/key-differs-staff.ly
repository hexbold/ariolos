% expect: key.differs
\version "2.26.0"
\language "english"

\header { title = "key-differs-staff" tagline = ##f }

% Two voices of one staff start in different keys.

up.1 = { c''1 }
low.1 = { c'1 }
up.2 = { c''1 }
low.2 = { c'1 }

upper = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \bar "|."
}
lower = {
  \voiceTwo \clef treble \key g \major \time 4/4
  \low.1 | \low.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } << \new Voice = "upper" \upper \new Voice = "lower" \lower >>
  \layout {}
  \midi {}
}
