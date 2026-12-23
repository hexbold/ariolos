\version "2.26.0"
\language "english"

\header { title = "Fixture" tagline = ##f }

% A piano piece of several systems for the display settings: paper, staff size, fit and the endless strip.

upper.1 = { g'4\mf( b'4 d''4 b'4) }
lower.1 = { <g b d'>2 <g b d'>2 }

upper.2 = { e'4 g'8 a'8 b'2 }
lower.2 = { <e g b>2 <e g b>2 }

upper.3 = { c''4-. e''4-. g''4-. e''4-. }
lower.3 = { <c e g>2 <c e g>2 }

upper.4 = { d''4 fs''8 e''8 d''2 }
lower.4 = { <d fs a>2 <d fs a c'>2 }

upper.5 = { b'8( c''8 d''8 e''8 d''4) b'4 }
lower.5 = { g,4 d4 g4 d4 }

upper.6 = { g'2 e'2 }
lower.6 = { e,4 b,4 e4 b,4 }

upper.7 = { a'8 b'8 c''8 d''8 e''4 c''4 }
lower.7 = { c4 g4 c'4 g4 }

upper.8 = { d''2. r4 }
lower.8 = { d4 a4 d'4 r4 }

upper.9 = { g'4( b'4 d''4 b'4) }
lower.9 = { <g b d'>2 <g b d'>2 }

upper.10 = { e'4 g'8 a'8 b'2 }
lower.10 = { <e g b>2 <e g b>2 }

upper.11 = { c''4-. e''4-. g''4-. e''4-. }
lower.11 = { <c e g>2 <c e g>2 }

upper.12 = { d''4 fs''8 e''8 d''2 }
lower.12 = { <d fs a>2 <d fs a c'>2 }

upper.13 = { b'8\p( c''8 d''8 e''8 d''4) b'4 }
lower.13 = { g,4 d4 g4 d4 }

upper.14 = { g'2 e'2 }
lower.14 = { e,4 b,4 e4 b,4 }

upper.15 = { a'8 b'8 c''8 d''8 e''4 c''4 }
lower.15 = { c4 g4 c'4 g4 }

upper.16 = { d''2. r4 }
lower.16 = { d4 a4 d'4 r4 }

upper.17 = { g'4( b'4 d''4 b'4) }
lower.17 = { <g b d'>2 <g b d'>2 }

upper.18 = { e'4 g'8 a'8 b'2 }
lower.18 = { <e g b>2 <e g b>2 }

upper.19 = { c''4-. e''4-. g''4-. e''4-. }
lower.19 = { <c e g>2 <c e g>2 }

upper.20 = { d''4 fs''8 e''8 d''2 }
lower.20 = { <d fs a>2 <d fs a c'>2 }

upper.21 = { b'8( c''8 d''8 e''8 d''4) b'4 }
lower.21 = { g,4 d4 g4 d4 }

upper.22 = { g'2 e'2 }
lower.22 = { e,4 b,4 e4 b,4 }

upper.23 = { a'8 b'8 c''8 d''8 e''4 c''4 }
lower.23 = { c4 g4 c'4 g4 }

upper.24 = { g'1 }
lower.24 = { <g, d g>1 }

upper = {
  \clef treble \key g \major \time 4/4 \tempo "Moderato" 4 = 96
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 |
  \upper.9 | \upper.10 | \upper.11 | \upper.12 | \upper.13 | \upper.14 | \upper.15 | \upper.16 |
  \upper.17 | \upper.18 | \upper.19 | \upper.20 | \upper.21 | \upper.22 | \upper.23 | \upper.24 |
  \bar "|."
}
lower = {
  \clef bass \key g \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 |
  \lower.9 | \lower.10 | \lower.11 | \lower.12 | \lower.13 | \lower.14 | \lower.15 | \lower.16 |
  \lower.17 | \lower.18 | \lower.19 | \lower.20 | \lower.21 | \lower.22 | \lower.23 | \lower.24 |
  \bar "|."
}

\score {
  \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
