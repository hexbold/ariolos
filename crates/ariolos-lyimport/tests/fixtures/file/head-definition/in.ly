\version "2.26.0"
\language "english"

\header { title = "T" tagline = ##f }

% ======================
% COMPOSITION NOTES
% Form: A (1-2)
% ======================

% lyrics of the verse
words = \lyricmode { la la }

% === BAR 1 ===
mel.1 = { c'2 d'2 }

melody = { \time 4/4 \mel.1 | }

\score {
  <<
    \new Staff \new Voice = "v" \melody
    \new Lyrics \lyricsto "v" \words
  >>
  \layout { }
  \midi { }
}
