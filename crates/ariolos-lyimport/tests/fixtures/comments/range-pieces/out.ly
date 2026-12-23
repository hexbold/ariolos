\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% Bars 1-2: Answer (bars 1-2)
mel.1 = { f''1 }

mel.2 = { g''1 }

% Bars 3-5: Theme over three bars
mel.3 = { c''1 }

mel.4 = { d''1 }

% end of theme; bar 4 was the climb
mel.5 = { e''1 }

mel.6 = { f''1 }

mel.7 = { g''1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 |
  \mel.5 | \mel.6 | \mel.7 |
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
