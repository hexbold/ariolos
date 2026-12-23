\version "2.26.0"
\language "english"

\header { title = "Context Music" tagline = ##f }

mel.1 = { c'1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "|."
}

\score {
  \context Staff = "main" \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
