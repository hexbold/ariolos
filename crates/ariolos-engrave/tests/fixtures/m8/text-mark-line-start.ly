\version "2.26.0"
\language "english"

\header { title = "text mark line start" tagline = ##f }

% \textMark at every bar line: one of them starts a line, where it begins at the staff.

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
  \mel.1 | \textMark "tutti" \mel.2 | \textMark "tutti" \mel.3 | \textMark "tutti" \mel.4 | \textMark "tutti" \mel.5 | \textMark "tutti" \mel.6 | \textMark "tutti" \mel.7 | \textMark "tutti" \mel.8 | \textMark "tutti" \mel.9 | \textMark "tutti" \mel.10 | \textMark "tutti" \mel.11 | \textMark "tutti" \mel.12 | \textMark "tutti" \mel.13 | \textMark "tutti" \mel.14 | \textMark "tutti" \mel.15 | \textMark "tutti" \mel.16 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
