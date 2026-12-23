\version "2.26.0"
\language "english"

\header { title = "Even Runs" tagline = ##f }

% Bar 1: the upper staff's wide chord needs more room than two thirty-seconds below give;
% both gaps widen alike. Bar 2: accidentals on every other sixteenth, the run stays even.
% Bar 3: one accidental keeps its own wider gap.

upper.1 = { c''16 <cs' es' gs' bs' ds''>16 r8 r4 r2 }
lower.1 = { c32 d32 e32 f32 g8 r4 r2 }

upper.2 = { f'16 fs'16 g'16 gs'16 a'16 as'16 b'16 c''16 cs''16 d''16 ds''16 e''16 f''16 fs''16 g''16 gs''16 }
lower.2 = { c2 c2 }

upper.3 = { b'16 c''16 d''16 e''16 fs''16 g''16 e''16 d''16 c''16 b'16 c''16 d''16 e''16 d''16 c''16 b'16 }
lower.3 = { g,2 g,2 }

upper.4 = { c''1 }
lower.4 = { c1 }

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
