\version "2.26.0"
\language "english"

% A part of a suite: the movement title in piece, at the left margin above the first
% system, with the poet, arranger and opus around it.

\header {
  title = "A Suite"
  subtitle = "In Three Parts"
  poet = "Words by Nobody"
  composer = "Composer"
  arranger = "arr. Somebody"
  piece = "2. The Second Part"
  opus = "Op. 7"
  tagline = ##f
}

vn.1 = { c''4 d''4 e''4 f''4 }
vn.2 = { g''1 }

violin = { \clef treble \key c \major \time 4/4 \vn.1 | \vn.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \violin
  \layout {}
  \midi {}
}
