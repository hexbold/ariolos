\version "2.26.0"
\language "english"

\header { title = "Clef Changes Inside Bars" tagline = ##f }

% Mid-bar clefs both ways, before chords, accidentals, eighths and a whole-bar note in the other hand.

upper.1 = { e''4 d''4 c''4 b'4 }
lower.1 = { c4 e4 \clef treble g'4 fs'4 }

upper.2 = { a'2 g'2 }
lower.2 = { <e' g'>4 c'4 \clef bass <a, e>4 cs4 }

upper.3 = { c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8 }
lower.3 = { d8 e8 f8 g8 \clef treble af'8 bf'8 c''8 d''8 }

upper.4 = { d'''1 }
lower.4 = { ef''4 \clef bass bf,4 \clef treble <c' ef' g'>4 \clef bass c4 }

upper.5 = { c'''2 \clef bass c'4 bf4 }
lower.5 = { c2 c,2 }

upper.6 = { a4 g4 \clef treble f''4 e''4 }
lower.6 = { f,1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
