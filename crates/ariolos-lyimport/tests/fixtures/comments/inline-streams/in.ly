\version "2.26.0"
\language "english"

\header {
  title = "Inline Streams"
  tagline = ##f
}

melody = {
  \clef treble \key c \major \time 4/4
  % C major: I (theme)
  c''4 d''4 e''4 f''4 |
  % G major: V
  g''1 |
  % C major: I
  c''1 |
  \bar "|."
}

bassline = {
  \clef bass \key c \major \time 4/4
  % C major: I
  c2 g,2 |
  % G major: V
  g,1 |
  % walking down to the end
  c1 |
  \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \melody
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
