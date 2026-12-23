\version "2.26.0"
\language "english"

\header { title = "Dorian Key" tagline = ##f }

% D dorian prints no signature (C major pattern).

mel.1 = { d'4 e'4 f'4 g'4 }
mel.2 = { a'4 b'4 c''4 d''4 }

mel = {
  \clef treble \key d \dorian \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
