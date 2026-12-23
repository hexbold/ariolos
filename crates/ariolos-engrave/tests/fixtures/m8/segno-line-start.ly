\version "2.26.0"
\language "english"

\header { title = "segno line start" tagline = ##f }

% \segnoMark 1 at every bar line: one of them starts a line, where it begins at the staff.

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
  \mel.1 | \segnoMark 1 \mel.2 | \segnoMark 1 \mel.3 | \segnoMark 1 \mel.4 | \segnoMark 1 \mel.5 | \segnoMark 1 \mel.6 | \segnoMark 1 \mel.7 | \segnoMark 1 \mel.8 | \segnoMark 1 \mel.9 | \segnoMark 1 \mel.10 | \segnoMark 1 \mel.11 | \segnoMark 1 \mel.12 | \segnoMark 1 \mel.13 | \segnoMark 1 \mel.14 | \segnoMark 1 \mel.15 | \segnoMark 1 \mel.16 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
