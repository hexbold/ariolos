\version "2.26.0"
\language "english"

\header { title = "Rests in Voices" tagline = ##f }

% Rests of one voice next to the notes of the other: moved by whole spaces, with a ledger line outside the staff.

mel.1 = { << { r4 g''4 r2 } \\ { c'4 r4 c'2 } >> }
mel.2 = { << { r4 d''4 r2 } \\ { e''4 r4 g'2 } >> }
mel.3 = { << { a''4 b''4 r2 } \\ { r2 c''2 } >> }
mel.4 = { << { r1 } \\ { f''4 g''4 a''4 g''4 } >> }
mel.5 = { << { g'4 f'4 e'4 f'4 } \\ { r1 } >> }
mel.6 = { << { r8 c''8 d''8 e''8 r2 } \\ { f'8 g'8 a'8 b'8 c'2 } >> }
mel.7 = { << { r4. d''8 e''2 } \\ { b'2 r2 } >> }
mel.8 = { << { b'2 r2 } \\ { g'2 f'2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
