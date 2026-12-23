\version "2.24.0"
\language "english"

% COMPOSITION NOTES: parser fixture, not a piece
% Blank lines between top-level comment runs stay.

%{ a block comment, then a blank line %}

\header { tagline = ##f }
% directly above the first bar

% === BAR 1 ===
rh.1 = { c''8\finger "4-5"~ c''4. d''4^\finger "3" e''4_\finger \markup { \finger "1-2" } }
lh.1 = { <c' e'>4\finger "1-2"~ <c' e'>4 \tuplet 3/2 { g8\finger "1"( a8 b8) } c'4\finger "4-5"\p }
% === BAR 2 ===
rh.2 = { \finger "3" g''2 f''4\finger "3"-. e''4\rightHandFinger #2 }
lh.2 = { c'2 \clef bass \finger "2" c2 }

rhMusic = { \rh.1 | \rh.2 | }
lhMusic = { \lh.1 | \lh.2 | }
free = { c'4\finger "1" d'4 _\finger #"2" e'4 -\rightHandFinger #3 f'4\finger"5" }

% a comment run in the tail

% and another, after a blank line
\score { << \new Staff \rhMusic \new Staff \lhMusic >> \layout { } }
% the end
