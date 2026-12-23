\version "2.26.0"
\language "english"

\header { title = "Two Scores" tagline = ##f }

mel.1 = { c''1 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \bar "|." }

\new Staff \with { midiInstrument = "flute" } \mel
\new Staff \with { midiInstrument = "oboe" } \mel
