\version "2.26.0"
\language "english"

\header { title = "A Long Melody" tagline = ##f }

% Ninety-six bars for line and page breaking (two pages): six sections of 16 bars, key changes at the double bars,
% mixed rhythm cells, chromatic notes with their naturals, ties across bar lines.

mel.1 = { d''4. a'8 g'4 e'4 }
mel.2 = { a'4. g'8 fs'4. b'8 }
mel.3 = { c''4. d''8 e''4. b'8 }
mel.4 = { g''1 }
mel.5 = { e''8 fs''8 g''8 fs''8 g''8 d''8 c''8 fs''8 }
mel.6 = { g''4 g''2. }
mel.7 = { fs''2. d''4 }
mel.8 = { g'1 }
mel.9 = { fs'2. b'4 }
mel.10 = { fs'4 a'2. }
mel.11 = { c''4. d''8 b'4. e''8 }
mel.12 = { fs''2. g'4 }
mel.13 = { b'4. g'8 a'4. g'8 }
mel.14 = { c''4 b'2. }
mel.15 = { a'4. d''8 d''4. fs''8~ }
mel.16 = { fs''2 d''4 g'4 }
mel.17 = { g'8 e'8 fs'8 g'8 a'2 }
mel.18 = { g'4. cs''8 b'4. fs'8 }
mel.19 = { e'2 fs'4. e'8 }
mel.20 = { e'4 g'4 d''2 }
mel.21 = { b'4 e''4 fs''8 g''8 fs''8 g''8 }
mel.22 = { fs''4 cs''8 cs''8 e''4 g''4 }
mel.23 = { d''4 d''4 cs''2~ }
mel.24 = { cs''4 cs''4 d''2 }
mel.25 = { cs''4 g'4 e'4 e'4 }
mel.26 = { fs'1 }
mel.27 = { e'2 e'4. fs'8 }
mel.28 = { b'2 d''2 }
mel.29 = { a'4. b'8 b'4 a'4 }
mel.30 = { e'2 e'4. fs'8 }
mel.31 = { e'4 e'4 fs'8 e'8 e'8 fs'8 }
mel.32 = { g'2 b'4 d''4 }
mel.33 = { c''4 d''8 c''8 d''4 e''4 }
mel.34 = { g''4 e''2.~ }
mel.35 = { e''4. b'8 c''4 fs''4 }
mel.36 = { g''4 g''4 e'2 }
mel.37 = { g'4 as'2. }
mel.38 = { b'4 c''4 b'4 d''4 }
mel.39 = { d''8. c''16 b'4 a'4 b'4 }
mel.40 = { d''4 fs''4 e'2 }
mel.41 = { e'4 g'4 fs'4 fs'4~ }
mel.42 = { fs'4 e'2. }
mel.43 = { e'8. e'16 e'4 e'4 fs'4 }
mel.44 = { e'2 e'4 e'4 }
mel.45 = { fs'1 }
mel.46 = { e'2. fs'4 }
mel.47 = { g'4 c''4 fs''8 g''8 g''8 e''8 }
mel.48 = { d''2 e''4 e''4 }
mel.49 = { b'4 c''4 e''4 b'4 }
mel.50 = { a'4. c''8 d''4 d''4 }
mel.51 = { e''8 g''8 e''8 g''8 g''8 d''8 as'8 b'8 }
mel.52 = { g'1 }
mel.53 = { g'8 g'8 a'8 g'8 a'8 b'8 e''8 b'8 }
mel.54 = { c''16 b'16 c''16 c''16 e''4 fs''4 g''4 }
mel.55 = { g''4. g''8 g''4. g''8 }
mel.56 = { fs''2. g'4 }
mel.57 = { b'8 a'8 d''4 a'4 a'4~ }
mel.58 = { a'4. d''8 fs''4 d''4 }
mel.59 = { e''2 g''4. d''8 }
mel.60 = { fs''2 e''4 g'4 }
mel.61 = { c''2 fs''4. gs''8 }
mel.62 = { g''4. g''8 d''4 e''4 }
mel.63 = { d''4 d''4 d''4 c''4~ }
mel.64 = { c''1 }
mel.65 = { b'8 ds''8 a'4 a'4 d''4 }
mel.66 = { e''4 fs''4 g''8 gs''8 g''8 g''8 }
mel.67 = { g''16 d''16 fs''16 g''16 e''4 d''4 a'4 }
mel.68 = { g'4 e'4 d''2 }
mel.69 = { e''8. b'16 a'4 e'4 g'4 }
mel.70 = { e'8 e'8 e'8 e'8 fs'2 }
mel.71 = { e'4. fs'8 g'4. b'8 }
mel.72 = { fs'2. d''4 }
mel.73 = { b'8 g'8 a'4 g'4 e'4~ }
mel.74 = { e'4 e'8 e'8 a'4 fs'4 }
mel.75 = { e'4 g'4 a'8 e'8 e'8 fs'8 }
mel.76 = { e'2 d''2 }
mel.77 = { fs''4 g''4 fs''2 }
mel.78 = { fs''4. g''8 g''4. g''8 }
mel.79 = { g''8 d''8 cs''8 cs''8 cs''8 b'8 cs''8 b'8 }
mel.80 = { ds''2. d''4 }
mel.81 = { e''4 gs''2. }
mel.82 = { g''4 fs''2.~ }
mel.83 = { fs''8 c''8 d''4 b'4 fs'4 }
mel.84 = { b'2 fs'4 g'4 }
mel.85 = { as'4 fs'2.~ }
mel.86 = { fs'16 e'16 a'16 e'16 fs'4 e'4 g'4 }
mel.87 = { e'4 e'2. }
mel.88 = { fs'2. g''4 }
mel.89 = { g''16 d''16 e''16 g''16 fs''4 g''4 fs''4 }
mel.90 = { g''1 }
mel.91 = { g''8 d''8 c''8 g'8 b'2 }
mel.92 = { g''1 }
mel.93 = { g''4 d''4 fs''8 e''8 g''8 e''8~ }
mel.94 = { e''4 fs''8 e''8 c''4 g'4 }
mel.95 = { a'2 d''4 a'4~ }
mel.96 = { a'4 g'4 g''2 }

mel = {
  \clef treble \key g \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \mel.12 | \mel.13 | \mel.14 | \mel.15 | \mel.16 | \bar "||" \key d \major \mel.17 |
  \mel.18 | \mel.19 | \mel.20 | \mel.21 | \mel.22 | \mel.23 | \mel.24 | \mel.25 | \mel.26 |
  \mel.27 | \mel.28 | \mel.29 | \mel.30 | \mel.31 | \mel.32 | \bar "||" \key e \minor \mel.33 |
  \mel.34 | \mel.35 | \mel.36 | \mel.37 | \mel.38 | \mel.39 | \mel.40 | \mel.41 | \mel.42 |
  \mel.43 | \mel.44 | \mel.45 | \mel.46 | \mel.47 | \mel.48 | \bar "||" \key g \major \mel.49 |
  \mel.50 | \mel.51 | \mel.52 | \mel.53 | \mel.54 | \mel.55 | \mel.56 | \mel.57 | \mel.58 |
  \mel.59 | \mel.60 | \mel.61 | \mel.62 | \mel.63 | \mel.64 | \bar "||" \key d \major \mel.65 |
  \mel.66 | \mel.67 | \mel.68 | \mel.69 | \mel.70 | \mel.71 | \mel.72 | \mel.73 | \mel.74 |
  \mel.75 | \mel.76 | \mel.77 | \mel.78 | \mel.79 | \mel.80 | \bar "||" \key g \major \mel.81 |
  \mel.82 | \mel.83 | \mel.84 | \mel.85 | \mel.86 | \mel.87 | \mel.88 | \mel.89 | \mel.90 |
  \mel.91 | \mel.92 | \mel.93 | \mel.94 | \mel.95 | \mel.96 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
