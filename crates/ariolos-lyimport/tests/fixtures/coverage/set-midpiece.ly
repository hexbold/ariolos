% expect: set.midpiece
% what: instrumentName
\version "2.26.0"
\language "english"

\header { title = "set-midpiece" tagline = ##f }

% A staff name set inside the music.

mel.1 = { c''2 \set Staff.instrumentName = "Flute" c''2 }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
