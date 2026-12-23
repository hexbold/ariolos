\version "2.26.0"
\language "english"

% Header texts wider than the page's lines: each is wrapped at its spaces onto lines of its
% own kind inside the margins (the dedication, the title, the piece and the copyright), and
% a word wider than a line alone (the address in the copyright) is set smaller to fit it.
% Short texts stay as they are.

\header {
  dedication = "For the choir and the orchestra of the old town by the harbour, who sang this first on a long winter evening"
  title = "A Title Much Too Long For One Line Of The Page Above The Music"
  composer = "Composer"
  piece = "First movement, with a description of its tempo, its character and its scoring that runs on past the right margin"
  opus = "Op. 1"
  copyright = "Copyright 2026. Free to copy and to perform under the licence at https://example.org/licences/scores/free-to-copy-and-to-perform/version-2/full-text-in-english-with-notes"
  tagline = ##f
}

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''1 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
