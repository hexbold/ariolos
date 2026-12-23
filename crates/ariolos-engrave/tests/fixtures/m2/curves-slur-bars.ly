\version "2.26.0"
\language "english"

\header { title = "Slurs across Bar Lines" tagline = ##f }

% Slurs across bar lines and line breaks: two-bar phrases, a slur over five bars that breaks at a line end, slurs ending on the first note of a line.

mel.1 = { e''8( d''8 c''8 b'8 a'8 g'8 f'8 e'8 }
mel.2 = { d'8 e'8 f'8 g'8 a'4) r4 }
mel.3 = { c''4( e''4 g''4 e''4 }
mel.4 = { c''2) g'2( }
mel.5 = { a'4 b'4 c''4 d''4 }
mel.6 = { e''4 f''4 g''4 a''4 }
mel.7 = { b''4 a''4 g''4 f''4 }
mel.8 = { e''4 d''4 c''4 b'4 }
mel.9 = { c''2) e'2( }
mel.10 = { f'8 g'8 a'8 b'8 c''8 d''8 e''8 f''8 }
mel.11 = { g''4 f''4 e''4 d''4 }
mel.12 = { c''1) }
mel.13 = { g'4( a'4 b'4 c''4 }
mel.14 = { d''1) }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \mel.12 | \mel.13 | \mel.14 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
