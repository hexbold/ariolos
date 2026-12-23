\version "2.26.0"
\language "english"

\header {
  title = "Unused Comments"
  tagline = ##f
}

% verse
% [alt] the alto holds the third
mel.1 = { a'2 c''2 }

% the turn
mel.2 = { b'2 g'2 }

mel.3 = { a'2 c''2 }

% [mel] a coda sketch
% [mel] never played
melody = { \clef treble \key a \minor \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
  \layout {}
  \midi {}
}
