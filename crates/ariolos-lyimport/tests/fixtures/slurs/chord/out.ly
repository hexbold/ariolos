\version "2.26.0"
\language "english"

\header {
  title = "Chord Slurs"
  tagline = ##f
}

rh.1 = { <c'' e''>4( <d'' f''>4 <e'' g''>4 <f'' a''>4) }

rh.2 = { <g'' b''>2 <c''' e'''>2 }

upper = { \clef treble \key c \major \time 4/4 \rh.1 | \rh.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \upper
  \layout {}
  \midi {}
}
