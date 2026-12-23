\version "2.26.0"
\language "english"

\header { title = "Note Values" tagline = ##f }

% Whole to sixty-fourth in one bar each, stepping across the middle line so stems and flags flip.

mel.1 = { g'1 }
mel.2 = { g'2 a'2 }
mel.3 = { g'4 a'4 b'4 c''4 }
mel.4 = { g'8 a'8 b'8 c''8 d''8 c''8 b'8 a'8 }
mel.5 = { g'16 a'16 b'16 c''16 d''16 c''16 b'16 a'16 g'16 a'16 b'16 c''16 d''16 c''16 b'16 a'16 }
mel.6 = { g'32 a'32 b'32 c''32 d''32 c''32 b'32 a'32 g'32 a'32 b'32 c''32 d''32 c''32 b'32 a'32 g'32 a'32 b'32 c''32 d''32 c''32 b'32 a'32 g'32 a'32 b'32 c''32 d''32 c''32 b'32 a'32 }
mel.7 = { g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 g'64 a'64 b'64 c''64 d''64 c''64 b'64 a'64 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
