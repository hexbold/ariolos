\version "2.26.0"
\language "english"

\header { title = "Beams in 2/2" tagline = ##f }

% Eight eighths.

mel.1 = { c'8 d'8 e'8 f'8 g'8 a'8 b'8 c''8 }

mel = {
  \clef treble \key c \major \time 2/2
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
