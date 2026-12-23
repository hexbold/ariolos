\version "2.26.0"
\language "english"

\header { title = "Four Voices" tagline = ##f }

% Voices three and four in a column: the third moves right of the first, the fourth left of the second.

mel.1 = { << { e''2 e''2 } \\ { c''2 b'2 } \\ { g'2 g'2 } \\ { e'2 d'2 } >> }
mel.2 = { << { e''2 d''2 } \\ { e'2 d'2 } \\ { g'2 b'2 } \\ { c''2 g'2 } >> }
mel.3 = { << { g''4 f''4 e''2 } \\ { c'4 d'4 e'2 } \\ { c''4 c''4 c''2 } \\ { g'4 a'4 g'2 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
