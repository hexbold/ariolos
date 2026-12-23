\version "2.26.0"
\language "english"

\header {
  title = "Title"
  subtitle = "Subtitle"
  subsubtitle = "Subsubtitle"
  composer = "Composer"
  arranger = "Arranger"
  poet = "Poet"
  opus = "Op. 1"
  piece = "Piece"
  meter = "Meter"
  dedication = "Dedication"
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
