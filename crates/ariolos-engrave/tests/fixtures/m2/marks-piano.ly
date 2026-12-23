\version "2.26.0"
\language "english"

\header { title = "Piano Marks" tagline = ##f }

% Piano: dynamics and hairpins in both hands, fingering above the right hand and below the left, pedal.

upper.1 = { e''4-3\p d''4-2 c''4-1 d''4-2 }
lower.1 = { c4-5 g4-1 e4-3 g4-1 }
pedal.1 = { s2\sustainOn s2\sustainOff\sustainOn }

upper.2 = { e''4\< f''4 g''4 a''4 }
lower.2 = { c4\p g4 e4 g4 }
pedal.2 = { s2\sustainOff\sustainOn s2\sustainOff\sustainOn }

upper.3 = { b''2\f a''4\> g''4 }
lower.3 = { g,4 d4 b,4 d4 }
pedal.3 = { s1\sustainOff\sustainOn }

upper.4 = { c'''1\p }
lower.4 = { <c, c>1 }
pedal.4 = { s2. s4\sustainOff }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \bar "|."
}
pianoPedal = {
  \time 4/4
  \pedal.1 | \pedal.2 | \pedal.3 | \pedal.4 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff << \new Voice = "leftHand" \lower \new Voice = "pedalControl" \pianoPedal >>
  >>
  \layout {}
  \midi {}
}
