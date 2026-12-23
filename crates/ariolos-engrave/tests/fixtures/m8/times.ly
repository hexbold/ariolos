\version "2.26.0"
\language "english"

\header { title = "times" tagline = ##f }

mel.1 = { c''2 c''4 }
mel.2 = { c''4 c''4 }
mel.3 = { c''2 c''2 }
mel.4 = { c''4. c''4. }
mel.5 = { c''4 c''4 c''4 c''4 c''4 }
mel.6 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 }
mel.7 = { c''8 c''8 c''8 c''8 c''8 c''8 c''8 }

mel = {
  \clef treble \key c \major \time 3/4
  \mel.1 | \time 2/4 \mel.2 | \time 2/2 \mel.3 | \time 6/8 \mel.4 | \time 5/4 \mel.5 | \time 7/8 \mel.6 | \time 2,2,3 7/8 \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
