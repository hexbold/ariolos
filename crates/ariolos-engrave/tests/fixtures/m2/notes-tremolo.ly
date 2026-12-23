\version "2.26.0"
\language "english"

\header { title = "Tremolos" tagline = ##f }

% Stem tremolos on quarters, halves, wholes, eighths and sixteenths, up and down, on chords; two-note tremolos as eighths, quarters, halves and wholes.

mel.1 = { c''4:32 a'4:16 e''4:8 <c' e' g'>4:32 }
mel.2 = { g'2:32 d''2:16 }
mel.3 = { f'1:32 }
mel.4 = { c''8:32 d''8:32 e'8:32 f'8:32 g'16:32 a'16:32 b'16:32 c''16:32 g'8:16 \repeat tremolo 2 { a'32 c''32 } }
mel.5 = { \repeat tremolo 4 { c'16 e'16 } \repeat tremolo 4 { d''16 f''16 } }
mel.6 = { \repeat tremolo 8 { a'16 c''16 } }
mel.7 = { \repeat tremolo 2 { g'16 b'16 } \repeat tremolo 4 { c''32 e''32 } \repeat tremolo 2 { <c' e'>16 <g' c''>16 } r4 }
mel.8 = { \repeat tremolo 4 { e'32 g'32 } \repeat tremolo 8 { b'32 g''32 } c''4:32 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
