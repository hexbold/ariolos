\version "2.26.0"
\language "english"

\header { title = "Rest Values" tagline = ##f }

% Each rest value after a note: eighth to sixty-fourth, dotted rests, the whole rest in 6/4.

mel.1 = { g'8 r8 r4 r2 }
mel.2 = { g'16 r16 r8 r4 r2 }
mel.3 = { g'32 r32 r16 r8 r4 r2 }
mel.4 = { g'64 r64 r32 r16 r8 r4 r2 }
mel.5 = { g'8 r4. r2 }
mel.6 = { g'4 r2. }
mel.7 = { g'16 r8. r4 r2 }
mel.8 = { g'2 r4. r8 }
mel.9 = { g'2 r1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \time 6/4 \mel.9 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
