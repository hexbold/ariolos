\version "2.26.0"
\language "english"

\header { title = "Dotted Notes" tagline = ##f }

% Dots on line and space notes, double dots, dotted beam pairs; the dot always sits in a space.

mel.1 = { g'2. b'4 }
mel.2 = { a'2. c''4 }
mel.3 = { g'4. a'8 b'4. c''8 }
mel.4 = { d''8. e''16 f''8. g''16 f''8. e''16 d''8. c''16 }
mel.5 = { g'16. a'32 b'16. c''32 d''16. e''32 f''16. g''32 f''16. e''32 d''16. c''32 b'16. a'32 g'16. a'32 }
mel.6 = { g'2.. a'8 }
mel.7 = { a'4.. b'16 c''2 }
mel.8 = { g'1. }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \time 6/4 \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
