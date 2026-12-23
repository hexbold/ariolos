\version "2.26.0"
\language "english"

\header { title = "Beam Quants" tagline = ##f }

% Beam ends on legal quants (sit, straddle, hang) without wedges: arpeggios, 16ths, 32nds above the staff, ledger notes below, dotted pairs, mixed 8th and 16th groups.

mel.1 = { d'8 f'8 a'8 c''8 c''8 a'8 f'8 d'8 }
mel.2 = { e'16 g'16 b'16 d''16 d''16 b'16 g'16 e'16 f'16 a'16 c''16 e''16 e''16 c''16 a'16 f'16 }
mel.3 = { g'8 b'8 c''8 e''8 f''8 d''8 b'8 g'8 }
mel.4 = { e'8 g'8 e'8 c''8 a'8 f'8 a'8 d''8 }
mel.5 = { d''32 e''32 f''32 g''32 a''32 b''32 c'''32 d'''32 d'''32 c'''32 b''32 a''32 g''32 f''32 e''32 d''32 r4 r4 }
mel.6 = { f8 a8 c'8 e'8 e'8 c'8 a8 f8 }
mel.7 = { c''8. d''16 e''8. f''16 g''8. f''16 e''8. d''16 }
mel.8 = { a'16 b'16 c''8 d''8 e''16 f''16 g''4 r4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
