\version "2.26.0"
\language "english"

\header { title = "abo" tagline = ##f }

mel.1 = { \autoBeamOff c''8 d''8 e''8 f''8 \autoBeamOn c''8 d''8 e''8 f''8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
