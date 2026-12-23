\version "2.26.0"
\language "english"

\header { title = "Count with marks" tagline = ##f }

% A repeat played three times ends where a rehearsal mark and a tempo change stand: the count
% stays nearest the staff over its closing sign, the mark and the tempo above it.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { d''4 e''4 f''4 g''4 }
mel.4 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 3 { \mel.1 | \mel.2 | } \mark \default \tempo "Allegro" 4 = 132 \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
