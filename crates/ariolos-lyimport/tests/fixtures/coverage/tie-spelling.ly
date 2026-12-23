% expect: music.tie
% what: tie:spelling
\version "2.26.0"
\language "english"

\header { title = "tie-spelling" tagline = ##f }

% A tie between two spellings of one sound: the Ariolos engraver ties equal spellings only.

mel.1 = { c''2 fs''2~ }
mel.2 = { gf''2 c''2 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
