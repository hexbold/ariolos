\version "2.26.0"
\language "english"

\header { title = "Pedal" tagline = ##f }

% Legato pedalling with retakes every half bar, a release with a gap, pedal over a line break.

upper.1 = { <e' g' c''>2 <f' a' c''>2 }
lower.1 = { c4 g4 f,4 c4 }
pedal.1 = { s2\sustainOn s2\sustainOff\sustainOn }

upper.2 = { <d' g' b'>2 <e' g' c''>2 }
lower.2 = { g,4 d4 c4 g4 }
pedal.2 = { s2\sustainOff\sustainOn s4. s8\sustainOff }

upper.3 = { <c' e' a'>2 <d' f' a'>2 }
lower.3 = { a,4 e4 d4 a4 }
pedal.3 = { s2\sustainOn s2\sustainOff\sustainOn }

upper.4 = { <b d' g'>2 <c' e' g'>2 }
lower.4 = { g,4 d4 c4 g4 }
pedal.4 = { s2\sustainOff\sustainOn s2\sustainOff\sustainOn }

upper.5 = { <c' f' a'>2 <d' f' b'>2 }
lower.5 = { f,4 c4 g,4 d4 }
pedal.5 = { s2\sustainOff\sustainOn s2\sustainOff\sustainOn }

upper.6 = { <c' e' g'>2 <c' e' a'>2 }
lower.6 = { c4 g4 a,4 e4 }
pedal.6 = { s2\sustainOff\sustainOn s2\sustainOff\sustainOn }

upper.7 = { <d' f' a'>2 <d' g' b'>2 }
lower.7 = { d4 a4 g,4 d4 }
pedal.7 = { s2\sustainOff\sustainOn s2\sustainOff\sustainOn }

upper.8 = { <e' g' c''>1 }
lower.8 = { <c, c>1 }
pedal.8 = { s2.\sustainOff\sustainOn s4\sustainOff }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 | \bar "|."
}
pianoPedal = {
  \time 4/4
  \pedal.1 | \pedal.2 | \pedal.3 | \pedal.4 | \pedal.5 | \pedal.6 | \pedal.7 | \pedal.8 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff << \new Voice = "leftHand" \lower \new Voice = "pedalControl" \pianoPedal >>
  >>
  \layout {}
  \midi {}
}
