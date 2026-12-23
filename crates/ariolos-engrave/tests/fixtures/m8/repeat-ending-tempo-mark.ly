\version "2.26.0"
\language "english"

\header { title = "Marks over endings" tagline = ##f }

% A tempo change and a rehearsal mark where the second ending starts, a text end mark where
% the first one ends: each stands under the brackets, none overlaps them.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { d''1 }
mel.4 = { c''2 c''2 }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 100
  \repeat volta 2 { \mel.1 | } \alternative { { \mel.2 | \textEndMark "to Coda" } { \tempo "Più mosso" 4 = 120 \mark \default \mel.3 | } }
  \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
