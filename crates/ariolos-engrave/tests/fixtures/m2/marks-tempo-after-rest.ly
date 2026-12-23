\version "2.26.0"
\language "english"

\header { title = "Tempo After a Rest" tagline = ##f }

% A tempo stands at its bar's first moment even when the top staff opens with a rest (bars 2, 3),
% rests through the bar (bar 4) or opens with a spacer (bar 5); a grace note at the bar's first
% moment counts (bar 6).

fl.1 = { c''2 d''2 }
fl.2 = { r4 e''4 f''2 }
fl.3 = { r4 \grace e''16 fs''8 g''8 a''2 }
fl.4 = { R1 }
fl.5 = { s4 b''4 a''2 }
fl.6 = { \grace d''16 e''4 f''4 g''2 }
fl.7 = { c'''1 }
vn.1 = { c'4 d'4 e'4 f'4 }
vn.2 = { g'4 a'4 b'4 c''4 }
vn.3 = { d''4 c''4 b'4 a'4 }
vn.4 = { g'4 a'4 g'4 e'4 }
vn.5 = { c''4 d''4 e''4 c''4 }
vn.6 = { f'4 g'4 a'4 f'4 }
vn.7 = { e'1 }

flutePart = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \tempo "Lento" 4 = 60 \fl.2 | \tempo "Mosso" 4 = 72 \fl.3 | \tempo "Andante" 4 = 80 \fl.4 |
  \tempo 4 = 88 \fl.5 | \tempo "Allegro" 4 = 120 \fl.6 | \fl.7 | \bar "|."
}
violinPart = {
  \clef treble \key c \major \time 4/4
  \vn.1 | \vn.2 | \vn.3 | \vn.4 | \vn.5 | \vn.6 | \vn.7 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" } \flutePart
    \new Staff \with { instrumentName = "Violin" } \violinPart
  >>
  \layout {}
  \midi {}
}
