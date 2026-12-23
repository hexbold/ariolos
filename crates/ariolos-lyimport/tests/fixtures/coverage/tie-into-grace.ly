% expect: music.tie
% what: tie:grace
\version "2.26.0"
\language "english"

\header { title = "tie-into-grace" tagline = ##f }

% A tie into a grace note of its pitch: LilyPond ends it on the grace note.

mel.1 = { c''4~ \grace { c''8 } c''4 d''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
