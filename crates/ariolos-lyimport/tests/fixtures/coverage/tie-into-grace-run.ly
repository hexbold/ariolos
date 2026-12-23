% expect: music.tie
% what: tie:grace
\version "2.26.0"
\language "english"

\header { title = "tie-into-grace-run" tagline = ##f }

% A tie past a grace note of another pitch into one of its own: LilyPond ends it there.

mel.1 = { c''4~ \grace { d''16 c''16 } c''4 d''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
