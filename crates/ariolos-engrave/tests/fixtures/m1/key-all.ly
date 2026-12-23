\version "2.26.0"
\language "english"

\header { title = "All Keys" tagline = ##f }

% The 15 major and the 15 minor signatures in treble clef; a double bar and a key change at every bar line.

mel.1 = { c'4 e'4 g'4 e'4 }
mel.2 = { g'4 b'4 d''4 b'4 }
mel.3 = { d'4 fs'4 a'4 fs'4 }
mel.4 = { a'4 cs''4 e''4 cs''4 }
mel.5 = { e'4 gs'4 b'4 gs'4 }
mel.6 = { b'4 ds''4 fs''4 ds''4 }
mel.7 = { fs'4 as'4 cs''4 as'4 }
mel.8 = { cs'4 es'4 gs'4 es'4 }
mel.9 = { cf''4 ef''4 gf''4 ef''4 }
mel.10 = { gf'4 bf'4 df''4 bf'4 }
mel.11 = { df'4 f'4 af'4 f'4 }
mel.12 = { af'4 c''4 ef''4 c''4 }
mel.13 = { ef'4 g'4 bf'4 g'4 }
mel.14 = { bf'4 d''4 f''4 d''4 }
mel.15 = { f'4 a'4 c''4 a'4 }
mel.16 = { a'4 c''4 e''4 c''4 }
mel.17 = { e'4 g'4 b'4 g'4 }
mel.18 = { b'4 d''4 fs''4 d''4 }
mel.19 = { fs'4 a'4 cs''4 a'4 }
mel.20 = { cs''4 e''4 gs''4 e''4 }
mel.21 = { gs'4 b'4 ds''4 b'4 }
mel.22 = { ds'4 fs'4 as'4 fs'4 }
mel.23 = { as'4 cs''4 es''4 cs''4 }
mel.24 = { af'4 cf''4 ef''4 cf''4 }
mel.25 = { ef'4 gf'4 bf'4 gf'4 }
mel.26 = { bf'4 df''4 f''4 df''4 }
mel.27 = { f'4 af'4 c''4 af'4 }
mel.28 = { c'4 ef'4 g'4 ef'4 }
mel.29 = { g'4 bf'4 d''4 bf'4 }
mel.30 = { d'4 f'4 a'4 f'4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \bar "||" \key g \major \mel.2 | \bar "||" \key d \major \mel.3 | \bar "||"
  \key a \major \mel.4 | \bar "||" \key e \major \mel.5 | \bar "||"
  \key b \major \mel.6 | \bar "||" \key fs \major \mel.7 | \bar "||"
  \key cs \major \mel.8 | \bar "||" \key cf \major \mel.9 | \bar "||"
  \key gf \major \mel.10 | \bar "||" \key df \major \mel.11 | \bar "||"
  \key af \major \mel.12 | \bar "||" \key ef \major \mel.13 | \bar "||"
  \key bf \major \mel.14 | \bar "||" \key f \major \mel.15 | \bar "||"
  \key a \minor \mel.16 | \bar "||" \key e \minor \mel.17 | \bar "||"
  \key b \minor \mel.18 | \bar "||" \key fs \minor \mel.19 | \bar "||"
  \key cs \minor \mel.20 | \bar "||" \key gs \minor \mel.21 | \bar "||"
  \key ds \minor \mel.22 | \bar "||" \key as \minor \mel.23 | \bar "||"
  \key af \minor \mel.24 | \bar "||" \key ef \minor \mel.25 | \bar "||"
  \key bf \minor \mel.26 | \bar "||" \key f \minor \mel.27 | \bar "||"
  \key c \minor \mel.28 | \bar "||" \key g \minor \mel.29 | \bar "||" \key d \minor \mel.30 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
