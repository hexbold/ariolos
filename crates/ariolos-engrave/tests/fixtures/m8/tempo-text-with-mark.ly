\version "2.26.0"
\language "english"

\header { title = "ttextmark" tagline = ##f }

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \tempo "Andante" \mark \default \mel.2 | \tempo "Lento" \sectionLabel "Coda" \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
