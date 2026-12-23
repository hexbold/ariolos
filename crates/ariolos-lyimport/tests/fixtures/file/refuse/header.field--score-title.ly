\version "2.24.0"
\language "english"
mel.1 = { c''4 d'' e'' f'' }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \header { title = "ScoreTitle" composer = "ScoreComposer" piece = "ScorePiece" tagline = ##f }
  \layout { } \midi { }
}
