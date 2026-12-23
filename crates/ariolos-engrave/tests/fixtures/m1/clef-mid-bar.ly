\version "2.26.0"
\language "english"

\header { title = "Clef Change Inside a Bar" tagline = ##f }

% Small clefs inside a bar, a beam running across a change, the key signature is not repeated mid-bar.

mel.1 = { c'4 d'4 \clef bass e4 f4 }
mel.2 = { g4 a4 b4 c'4 }
mel.3 = { d'4 e'4 \clef treble f'4 g'4 }
mel.4 = { a'4 b'4 c''4 d''4 }
mel.5 = { e''8 d''8 c''8 b'8 \clef bass a8 g8 f8 e8 }
mel.6 = { d8 e8 f8 g8 \clef alto a8 b8 c'8 d'8 }
mel.7 = { e'4 d'4 \clef treble c'4 b4 }

mel = {
  \clef treble \key d \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
