\version "2.26.0"
\language "english"

\header { title = "Fermatas on Rests of Two Voices" tagline = ##f }

% Fermatas on whole-bar rests follow their voice: voice 1 above, voice 2 below (bars 1, 2); a
% forced ^ stays above (bar 3), a single voice above (bar 4); a voice 2 half rest below (bar 5).

rf.1 = { << { R1\fermata } \\ { R1\fermata } >> }
rf.2 = { << { a'2~ a'2\fermata } \\ { R1\fermata } >> }
rf.3 = { << { c''1 } \\ { R1^\fermata } >> }
rf.4 = { R1\fermata }
rf.5 = { << { e''2 d''2 } \\ { c''2 r2\fermata } >> }

rfPart = { \clef treble \key c \major \time 4/4 \rf.1 | \rf.2 | \rf.3 | \rf.4 | \rf.5 | \bar "|." }
\score {
  \new Staff \with { instrumentName = "Oboes" } \rfPart
  \layout {}
  \midi {}
}
