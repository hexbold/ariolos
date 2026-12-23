\version "2.26.0"
\language "english"

\header {
  title = "Crescendo To An Accent"
  tagline = ##f
}

% Our player's crescendo for the word runs through the accent; `\cresc` would stop there.

mel.1 = { c''2\p_\markup { \italic "cresc." } d''2 }

mel.2 = { g''2\sf e''2\f }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
