\version "2.26.0"
\language "english"

\header { title = "Key Change Cancellation" tagline = ##f }

% Naturals cancel the old signature at each change.

mel.1 = { d'4 fs'4 a'4 fs'4 }
mel.2 = { e'4 g'4 cs''2 }
mel.3 = { bf'4 g'4 ef'4 g'4 }
mel.4 = { a'4 cs''4 e''4 cs''4 }
mel.5 = { bf'4 d''4 f''4 d''4 }
mel.6 = { af'4 c''4 d''4 ef''4 }
mel.7 = { e''4 d''4 b'4 c''4 }

mel = {
  \clef treble \key d \major \time 4/4
  \mel.1 | \mel.2 | \bar "||" \key ef \major \mel.3 | \key a \major \mel.4 |
  \key bf \major \mel.5 | \key af \major \mel.6 | \key c \major \mel.7 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
