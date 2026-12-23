\version "2.26.0"
\language "english"

\header { title = "Beam Hooks" tagline = ##f }

% Dotted eighth and sixteenth, the sixteenth gets a hook.

mel.1 = { c'8. d'16 e'8. f'16 g'8. a'16 b'8. c''16 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
