\version "2.26.0"
\language "english"

\header { title = "grm" tagline = ##f }

mel.1 = { \acciaccatura { d''8 e''8 } c''4 \grace { c''16-. d''16( } e''4) \appoggiatura { d''8\p } c''4 \grace { <c'' e''>16 } d''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
