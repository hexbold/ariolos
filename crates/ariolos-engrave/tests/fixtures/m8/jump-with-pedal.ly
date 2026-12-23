\version "2.26.0"
\language "english"

\header { title = "jump with pedal" tagline = ##f }

% A jump below a piano with pedal marks: under the pedal line.
upper.1 = { c''4 d''4 e''4 f''4 }
lower.1 = { c4 g,4 c4 g,4 }
pedal.1 = { s2\sustainOn s2\sustainOff }

upper.2 = { g''1 }
lower.2 = { c1 }
pedal.2 = { s4\sustainOn s2.\sustainOff }

upper = { \clef treble \key c \major \time 4/4 \upper.1 | \jump "D.C. al Fine" \upper.2 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lower.1 | \lower.2 | \bar "|." }
pianoPedal = { \time 4/4 \pedal.1 | \pedal.2 | \bar "|." }

\score {
  \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff << \new Voice = "leftHand" \lower \new Voice = "pedalControl" \pianoPedal >>
  >>
  \layout {}
  \midi {}
}
