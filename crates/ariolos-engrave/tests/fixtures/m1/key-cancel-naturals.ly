\version "2.26.0"
\language "english"

\header { title = "Key Cancellation" tagline = ##f }

% Naturals cancel exactly the accidentals the next key does not keep; sharps to flats, partial and full cancellation.

mel.1 = { d'4 fs'4 a'4 fs'4 }
mel.2 = { a'4 cs''4 e''4 cs''4 }
mel.3 = { g'4 b'4 d''4 b'4 }
mel.4 = { ef'4 g'4 bf'4 g'4 }
mel.5 = { f'4 a'4 c''4 a'4 }
mel.6 = { c'4 e'4 g'4 e'4 }
mel.7 = { fs'4 a'4 cs''4 a'4 }
mel.8 = { c'4 ef'4 g'4 ef'4 }
mel.9 = { c'4 e'4 g'4 e'4 }
mel.10 = { bf'4 d''4 f''4 d''4 }
mel.11 = { e'4 gs'4 b'4 gs'4 }
mel.12 = { af'4 c''4 ef''4 c''4 }

mel = {
  \clef treble \key d \major \time 4/4
  \mel.1 | \bar "||" \key a \major \mel.2 | \bar "||" \key g \major \mel.3 | \bar "||"
  \key ef \major \mel.4 | \bar "||" \key f \major \mel.5 | \bar "||"
  \key c \major \mel.6 | \bar "||" \key fs \minor \mel.7 | \bar "||"
  \key c \minor \mel.8 | \bar "||" \key c \major \mel.9 | \bar "||"
  \key bf \major \mel.10 | \bar "||" \key e \major \mel.11 | \bar "||" \key af \major \mel.12 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
