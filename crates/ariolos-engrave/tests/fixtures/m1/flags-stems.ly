\version "2.26.0"
\language "english"

\header { title = "Flags and Stems" tagline = ##f }

% Unbeamed notes with flags, stems up below and down above the middle line; one, two, three and four flags.

mel.1 = { g'8 r8 r4 d''8 r8 r4 }
mel.2 = { g'16 r16 r8 r4 d''16 r16 r8 r4 }
mel.3 = { g'32 r32 r16 r8 r4 d''32 r32 r16 r8 r4 }
mel.4 = { g'64 r64 r32 r16 r8 r4 d''64 r64 r32 r16 r8 r4 }
mel.5 = { g'8. r16 r4 d''8. r16 r4 }
mel.6 = { c'8 r8 r4 b'8 r8 r4 }
mel.7 = { a8 r8 r4 f''8 r8 r4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
