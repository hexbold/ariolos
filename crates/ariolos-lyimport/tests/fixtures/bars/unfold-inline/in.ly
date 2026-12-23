\version "2.26.0"
\language "english"

\header { title = "Written Out" tagline = ##f }

motif = { c''8 d''8 e''8 f''8 g''2 }

melody = {
  \clef treble \key c \major \time 4/4
  \repeat unfold 2 {
    % the motif twice
    \motif |
  }
  { c'''1 } |
  \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
