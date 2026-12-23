\version "2.26.0"
\language "english"

\header { title = "Repeat Volta" tagline = ##f }

% Repeats without alternatives: one at the start, one in the middle, two back to back.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 g''2 }
mel.3 = { a''4 g''4 f''4 e''4 }
mel.4 = { d''1 }
mel.5 = { e''4 f''4 g''4 a''4 }
mel.6 = { b''2 g''2 }
mel.7 = { c'''4 b''4 a''4 g''4 }
mel.8 = { f''1 }
mel.9 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | \mel.2 | }
  \mel.3 |
  \repeat volta 2 { \mel.4 | \mel.5 | }
  \repeat volta 2 { \mel.6 | \mel.7 | }
  \mel.8 | \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
