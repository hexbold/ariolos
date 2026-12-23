% expect: music.unsupported
% what: \ictus
\version "2.26.0"
\language "english"

\header { title = "greg" tagline = ##f }

mel.1 = { c''4\ictus c''4\accentus c''4\circulus c''4\semicirculus }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
