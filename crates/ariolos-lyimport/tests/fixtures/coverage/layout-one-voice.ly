% expect: layout.lilypond
% what: \oneVoice
\version "2.26.0"
\language "english"

\header { title = "onev" tagline = ##f }

mel.1 = { << { e''2 d''2 } \\ { c''2 b'2 } >> }
mel.2 = { \oneVoice c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
