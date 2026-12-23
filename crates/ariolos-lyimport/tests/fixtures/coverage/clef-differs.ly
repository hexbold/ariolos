% expect: clef.differs
\version "2.26.0"
\language "english"

\header { title = "clef-differs" tagline = ##f }

% Two voices of one staff change to different clefs at one moment.

up.1 = { c''2 \clef bass c2 }
low.1 = { c'2 \clef alto c'2 }
up.2 = { c1 }
low.2 = { c1 }

upper = {
  \voiceOne \clef treble \key c \major \time 4/4
  \up.1 | \up.2 | \bar "|."
}
lower = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \low.1 | \low.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } << \new Voice = "upper" \upper \new Voice = "lower" \lower >>
  \layout {}
  \midi {}
}
