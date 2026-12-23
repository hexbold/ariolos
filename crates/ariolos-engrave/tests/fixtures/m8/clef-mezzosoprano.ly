\version "2.26.0"
\language "english"

\header { title = "mezzosoprano" tagline = ##f }

mel.1 = { e'8 fs'8 gs'8 a'8 b'8 cs''8 ds''8 e''8 }
mel.2 = { af'8 bf'8 c''8 df''8 ef''8 f''8 g''8 af''8 }
mel.3 = { c'4 d'4 \clef "mezzosoprano" e'4 fs'4 }
mel.4 = { e'1 }

mel = {
  \clef "mezzosoprano" \key e \major \time 4/4
  \mel.1 | \key af \major \mel.2 | \clef treble \key e \major \mel.3 | \mel.4 | \bar "|."
}

\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
