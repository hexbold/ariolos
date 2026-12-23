\version "2.26.0"
\language "english"

\header { title = "fch" tagline = ##f }

mel.1 = { c''8\finger "4-5" ~ c''8 r8 r8 <c'' e''\finger "3-4" g''>2 }
mel.2 = { <c'' e''>2\finger "1-2" c''4^\finger "4-5" c''4_\finger "2-1" }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
