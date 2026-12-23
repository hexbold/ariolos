\version "2.26.0"
\language "english"

\header { title = "Tempo Marks" tagline = ##f }

% Tempo marks with and without text, changes at bar lines, half and dotted beat units.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { a''4 g''4 f''4 e''4 }
mel.4 = { d''1 }
mel.5 = { c''2 e''2 }
mel.6 = { g''1 }
mel.7 = { c''4. d''8 e''8 f''8 }
mel.8 = { g''4. c''4. }

mel = {
  \clef treble \key c \major \time 4/4 \tempo "Andante" 4 = 72
  \mel.1 | \mel.2 |
  \tempo 4 = 96
  \mel.3 | \mel.4 |
  \tempo "Allegro con brio" 2 = 80
  \mel.5 | \mel.6 |
  \time 6/8 \tempo "Allegretto" 4. = 60
  \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
