\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% ======================
% COMPOSITION NOTES
% Form: A (1-2)
% ======================

mel.1 = { c'2 d'2 }

% lyrics of the verse
words = \lyricmode { la la }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | }

\score {
  <<
    \new Staff \with { midiInstrument = "acoustic grand" } \new Voice = "v" \melody
    \new Lyrics \lyricsto "v" \words
  >>
  \layout {}
  \midi {}
}
