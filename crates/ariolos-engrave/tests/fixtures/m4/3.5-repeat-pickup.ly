\version "2.26.0"
\language "english"

\header { title = "Repeat With Pickup" tagline = ##f }

% A repeat that starts with the pickup and one that ends the piece; a key change at the second repeat.

mel.0 = { g'4 }
mel.1 = { c''4 d''4 e''4 c''4 }
mel.2 = { d''2 b'4 g'4 }
mel.3 = { c''2. g'4 }
mel.4 = { a'4 b'4 c''4 d''4 }
mel.5 = { e''2 fs''2 }
mel.6 = { g''2 d''2 }
mel.7 = { g''1 }

mel = {
  \clef treble \key c \major \time 4/4 \partial 4
  \repeat volta 2 { \mel.0 | \mel.1 | \mel.2 | \mel.3 | }
  \mel.4 |
  \key g \major
  \repeat volta 2 { \mel.5 | \mel.6 | \mel.7 | }
  \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
