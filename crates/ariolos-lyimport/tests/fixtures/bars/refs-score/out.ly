\version "2.26.0"
\language "english"

\header {
  title = "References in the Score"
  tagline = ##f
}

mel.1  = { e'4 fs'4 g'4 a'4 }
bass.1 = { c1               }

mel.2  = { g'1 }
bass.2 = { g,1 }

mel = {
  % the tune
  \clef treble \key g \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

bass = { \clef bass \key g \major \time 4/4 \bass.1 | \bass.2 | \bar "|." }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \mel
    \new Staff \with { midiInstrument = "cello" } \bass
  >>
  \layout {}
  \midi {}
}
