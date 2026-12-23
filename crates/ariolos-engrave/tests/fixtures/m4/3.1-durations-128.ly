\version "2.26.0"
\language "english"

\header { title = "Short Durations" tagline = ##f }

% 128th notes and rests, a double-dotted eighth, every rest value down to the 128th.

mel.1 = { g'8 a'128 b'128 c''128 d''128 e''128 d''128 c''128 b'128 a'128 b'128 c''128 d''128 e''128 f''128 g''128 a''128 g''4 }
mel.2 = { r128 g'128 a'64 b'32 c''16 d''8 e''4 }
mel.3 = { c''8.. d''32 r64 e''64 r32 f''16 r8 }
mel.4 = { <c'' e''>64 <d'' f''>64 <e'' g''>32 r16 r8 r4 }
mel.5 = { c''2 }

mel = {
  \clef treble \key c \major \time 2/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
