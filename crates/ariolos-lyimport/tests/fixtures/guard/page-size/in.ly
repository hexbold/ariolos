\version "2.24.0"
\language "english"
#(set-global-staff-size 18) % small print

\header {
  title = "Page Size"
  tagline = ##f
}

#(set-default-paper-size "a4" 'landscape)

\paper {
  #(set-paper-size "a4")
  % margins as LilyPond sets them
}

% A short tune.
mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { g'1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
