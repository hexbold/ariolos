\version "2.26.0"
\language "english"

\header { title = "Two Verses" tagline = ##f }

% Two verses under one staff: two lyric lines bound to the same voice, one baseline each.

mel.1 = { g'4 g'4 a'4 b'4 }
mel.2 = { c''4 b'4 a'2 }
mel.3 = { e'4 f'4 g'4 a'4 }
mel.4 = { g'2 r2 }
mel.5 = { c''4 c''4 b'4( a'4) }
mel.6 = { g'4 a'4 b'2 }
mel.7 = { a'4 g'4 f'4 d'4 }
mel.8 = { e'2 c'2 }

verseOne = \lyricmode {
  Morn -- ing comes so qui -- et -- ly,
  o -- ver hill and tree;
  sing a -- long, __ the day is long,
  sing it home with me.
}

verseTwo = \lyricmode {
  Eve -- ning falls on ev -- ery field,
  shad -- ows on the sea;
  hum a -- long, __ the night is long,
  hum it home to me.
}

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
    \new Lyrics \lyricsto "melody" \verseTwo
  >>
  \layout {}
  \midi {}
}
