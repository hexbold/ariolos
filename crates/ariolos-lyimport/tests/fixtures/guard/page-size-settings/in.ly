\version "2.24.0"
\language "english"

\header {
  title = "Page Size Settings"
  tagline = ##f
}

\paper {
  % A4, with LilyPond's indent switched off
  #(set-paper-size "a4")
  indent = 0 % no indent
}

mel.1 = { c'4 d'4 e'4 f'4 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
