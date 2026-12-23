\version "2.26.0"
\language "english"

\header { title = "breatheline" tagline = ##f }

mel.1 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.2 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.3 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.4 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.5 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.6 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.7 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.8 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.9 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.10 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.11 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.12 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.13 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.14 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.15 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }
mel.16 = { c''8 d''8 e''8 f''8 g''8 f''8 e''8 d''8 \breathe }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
