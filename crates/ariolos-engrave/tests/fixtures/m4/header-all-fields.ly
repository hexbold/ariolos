\version "2.26.0"
\language "english"

% Every header field the title block prints: the centred lines, the left and right
% texts, the piece and opus line above the first system, the copyright at the foot.

\header {
  dedication = "Dedication"
  title = "Title"
  subtitle = "Subtitle"
  subsubtitle = "Subsubtitle"
  poet = "Poet"
  composer = "Composer"
  meter = "Meter"
  arranger = "Arranger"
  piece = "Piece"
  opus = "Op. 1"
  copyright = "Copyright"
  tagline = ##f
}

mel.1 = { c''1 }
mel.2 = { c''1 }

mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
