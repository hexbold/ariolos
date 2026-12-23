\version "2.26.0"
\language "english"

\header { title = "fine line end" tagline = ##f }

% \fine at every bar line: one of them ends a line.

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
mel.13 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.14 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.15 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }
mel.16 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \fine \mel.2 | \fine \mel.3 | \fine \mel.4 | \fine \mel.5 | \fine \mel.6 | \fine \mel.7 | \fine \mel.8 | \fine \mel.9 | \fine \mel.10 | \fine \mel.11 | \fine \mel.12 | \fine \mel.13 | \fine \mel.14 | \fine \mel.15 | \fine \mel.16 |
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
