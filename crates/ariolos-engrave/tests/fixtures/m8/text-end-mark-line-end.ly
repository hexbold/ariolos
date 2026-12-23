\version "2.26.0"
\language "english"

\header { title = "text end mark line end" tagline = ##f }

% \textEndMark at every bar line: one of them ends a line, inside the staff lines.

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
  \mel.1 | \textEndMark "to Coda" \mel.2 | \textEndMark "to Coda" \mel.3 | \textEndMark "to Coda" \mel.4 | \textEndMark "to Coda" \mel.5 | \textEndMark "to Coda" \mel.6 | \textEndMark "to Coda" \mel.7 | \textEndMark "to Coda" \mel.8 | \textEndMark "to Coda" \mel.9 | \textEndMark "to Coda" \mel.10 | \textEndMark "to Coda" \mel.11 | \textEndMark "to Coda" \mel.12 | \textEndMark "to Coda" \mel.13 | \textEndMark "to Coda" \mel.14 | \textEndMark "to Coda" \mel.15 | \textEndMark "to Coda" \mel.16 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
