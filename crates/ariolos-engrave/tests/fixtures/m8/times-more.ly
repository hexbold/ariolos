\version "2.26.0"
\language "english"

\header { title = "times2" tagline = ##f }

mel.1 = { c''4. c''4. c''4. c''4. }
mel.2 = { c''2. c''2. }
mel.3 = { c''8 c''8 c''8 }
mel.4 = { c''4. c''4. c''4. }

mel = {
  \clef treble \key c \major \time 12/8
  \mel.1 | \time 6/4 \mel.2 | \time 3/8 \mel.3 | \time 9/8 \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
