\version "2.26.0"
\language "english"

\header { title = "Twinkle" tagline = ##f }

% One verse: hyphens inside words, an extender over a tied note, a melisma written with _, a rest,
% a word ending on a single note with __ (no melisma, so no line).

mel.1 = { c'4 c'4 g'4 g'4 }
mel.2 = { a'4 a'4 g'2 }
mel.3 = { f'4 f'4 e'4 e'4 }
mel.4 = { d'4 d'4 c'2~ }
mel.5 = { c'2 r4 g'4 }
mel.6 = { g'4 g'4 f'4 f'4 }
mel.7 = { e'4 e'4 d'4 g'4 }
mel.8 = { g'4 f'4 f'4 e'4 }
mel.9 = { e'4 f'4 e'4 r4 }
mel.10 = { c'4 c'4 g'4 g'4 }
mel.11 = { a'4 a'4 g'2 }
mel.12 = { f'4 f'4 e'4 e'4 }
mel.13 = { d'4 d'4 c'2 }

verseOne = \lyricmode {
  Twin -- kle, twin -- kle, lit -- tle star, __
  how I won -- der what you are! __
  Up a -- bove the world so high, like a dia -- mond in the sky, __ _ _
  twin -- kle, twin -- kle, lit -- tle star,
  how I won -- der what you are!
}

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 |
  \mel.11 | \mel.12 | \mel.13 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
