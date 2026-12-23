\version "2.24.0"
\language "english"
\header { title = "Top Title" tagline = ##f }
mel.1 = { c''4 d'' e'' f'' }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | }
\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \header { composer = "ScoreComposer" subtitle = "ScoreSubtitle" piece = "ScorePiece" }
  \layout { } \midi { }
}
