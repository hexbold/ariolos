\version "2.26.0"
\language "english"

\header {
  title = "Voices Across Bar Lines"
  tagline = ##f
}

% bars 1-3: two voices, tied and slurred over the bar lines
org.1 = { << { g'2( f'2 } \\ { c'1 } >> }

org.2 = { << { e'1~ } \\ { c'1 } >> }

org.3 = { << { e'2) d'2 } \\ { b1 } >> }

% bars 4-5: one voice group per bar, nothing to split
org.4 = { << { c'1 } \\ { a2 g2~ } >> }

org.5 = { << { b1 } \\ { g1 } >> }

organ = { \clef treble \key c \major \time 4/4 \org.1 | \org.2 | \org.3 | \org.4 | \org.5 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Organ" shortInstrumentName = "Org." midiInstrument = "church organ" } \organ
  \layout {}
  \midi {}
}
