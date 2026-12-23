\version "2.24.0"
\language "english"
\header { title = "Paper comments" tagline = ##f }
% The page settings go; their comments stay where the block was.
\paper {
  % page comment
  indent = 0 % trailing
  % last
}
mel.1 = { c'4 d' e' f' }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout { % in the score's layout
    indent = 0
  }
  \midi {}
}
\layout {
  % a top-level layout block of page settings
  ragged-right = ##t
}
