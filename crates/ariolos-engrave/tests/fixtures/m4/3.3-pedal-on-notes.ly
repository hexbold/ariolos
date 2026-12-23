\version "2.26.0"
\language "english"

\header { title = "Pedal On Notes" tagline = ##f }

% Pedal marks on the notes of the left hand, no pedal stream: a depression, two changes, a
% release, and a pedal held to the end under a fermata.

upper.1 = { e''4 d''4 c''4 e''4 }
lower.1 = { c4\sustainOn g4 e4 g4 }

upper.2 = { f''4 e''4 d''4 f''4 }
lower.2 = { f,4\sustainOff\sustainOn c4 a,4 c4 }

upper.3 = { e''2 d''2 }
lower.3 = { g,2\sustainOff\sustainOn b,4 d4\sustainOff }

upper.4 = { <a' d''>1\fermata }
lower.4 = { d,1\sustainOn\fermata }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
