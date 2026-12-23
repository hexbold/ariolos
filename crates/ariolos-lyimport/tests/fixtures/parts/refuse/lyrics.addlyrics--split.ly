\version "2.26.0"
\language "english"

\header {
  title = "Addlyrics Poly"
  tagline = ##f
}

mel.1 = { c'4 d'4 e'4 f'4 }
mel.2 = { << { g'4 a'4 b'4 c''4 } \\ { e'2 f'8 f'8 f'4 } >> }
mel.3 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody \addlyrics { a b c d e f g h i j k }
  \layout {}
  \midi {}
}
