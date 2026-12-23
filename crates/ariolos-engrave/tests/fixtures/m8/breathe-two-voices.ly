\version "2.26.0"
\language "english"

\header { title = "breathevoices" tagline = ##f }

mel.1 = { << { e''2 \breathe e''2 } \\ { c''2 \breathe c''2 } >> }
mel.2 = { << { e''4 f''4 \breathe g''2 } \\ { c''1 } >> }
mel.3 = { << { e''2 e''2 } \\ { c''4 b'4 \caesura a'2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
