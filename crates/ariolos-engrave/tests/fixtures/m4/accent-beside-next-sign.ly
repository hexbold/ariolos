\version "2.26.0"
\language "english"

\header { title = "An Accent Beside The Next Note's Sign" tagline = ##f }

% In a squeezed line the next note's sign stands beside an accent's box: the accent steps aside
% by a hair and keeps its height, instead of standing over the sign.

% Bars 1 to 4 fill the line so that it is squeezed. Bar 5: both accents stand beside the next
% note's sign and are pushed up. Bar 6: no sign, the accent stays in place.

vn.1 = { c''4 e''4 g''4 c'''4 }
vn.2 = { c''4 g''4 e''4 c''4 }
vn.3 = { c''4 e''4 g''4 c'''4 }
vn.4 = { c''4 g''4 e''4 c''4 }
vn.5 = { c''8-> bf''8 a''8 g''8 c''8-> b''8 a''8 g''8 }
vn.6 = { c''8-> b''8 a''8 g''8 c''2 }

vnPart = {
  \clef treble \key c \major \time 4/4
  \vn.1 | \vn.2 | \vn.3 | \vn.4 | \vn.5 | \vn.6 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \vnPart
  \layout {}
  \midi {}
}
