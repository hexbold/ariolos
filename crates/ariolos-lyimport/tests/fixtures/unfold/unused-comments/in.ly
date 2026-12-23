\version "2.26.0"
\language "english"

\header { title = "Unused Comments" tagline = ##f }

% verse
alt.1 = { e'1 } % the alto holds the third
mel.1 = { a'2 c''2 }

% the turn
mel.2 = { b'2 g'2 }

% a coda sketch
mel.3 = {
  % never played
  c''1
}

melody = {
  \clef treble \key a \minor \time 4/4
  \mel.1 | \mel.2 | \mel.1 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
  \layout {}
  \midi {}
}
