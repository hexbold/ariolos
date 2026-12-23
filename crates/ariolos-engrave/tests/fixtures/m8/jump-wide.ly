\version "2.26.0"
\language "english"

\header { title = "jump wide" tagline = ##f }

% End texts wider than the room their bar would have: at the end of the first bar of each line
% (bars 1, 5 and 9), where no bar before gives room to the left. Each ends at its bar line,
% inside its bar, which gives it the room.

mel.1 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.2 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.3 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.4 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.5 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.6 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.7 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.8 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.9 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.10 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.11 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.12 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \jump "D.S. al Coda e poi la Coda" \mel.2 | \mel.3 | \mel.4 | \mel.5 | \textEndMark "to the Coda, then the Trio" \mel.6 | \mel.7 | \mel.8 | \mel.9 | \jump "D.S. al Coda e poi la Coda" \mel.10 | \mel.11 | \mel.12 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
