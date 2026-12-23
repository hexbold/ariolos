\version "2.24.0"
\language "english"

\header {
  title = "Played First"
  tagline = ##f
}

vn.1 = { g'4 a'4 b'4 c''4 }
vn.2 = { d''1 }

violin = { \clef treble \key g \major \time 4/4 \tempo 4 = 100 \vn.1 | \vn.2 | \bar "|." }

\include "articulate.ly"

% heard
\score {
  \unfoldRepeats \articulate \new Staff \with { midiInstrument = "violin" } \violin
  \midi { }
}

% seen
\score {
  \new Staff \with { midiInstrument = "violin" } \violin
  \layout { }
}
