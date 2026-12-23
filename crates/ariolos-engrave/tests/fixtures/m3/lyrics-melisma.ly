\version "2.26.0"
\language "english"

\header { title = "Gloria" tagline = ##f }

% Melismas under slurs (one syllable, then hyphens or an extender to the next), a melisma over a
% tie, rests between phrases, melismas that cross a bar line.

mel.1 = { e''4( d''8 c''8 d''8 c''8 b'8 c''8) }
mel.2 = { a'4( b'4) c''4( b'4) }
mel.3 = { r4 g'4 g'4( a'8) f'8 }
mel.4 = { e'4~ e'8 d'8 c'2 }
mel.5 = { r4 c''4( b'4 a'4 }
mel.6 = { g'2) a'8( g'8 f'8 e'8) }
mel.7 = { d'4( e'8 f'8) e'4( d'4) }
mel.8 = { c'4 c'2 r4 }

verseOne = \lyricmode {
  Glo -- ri -- a __ in ex -- cel -- sis __ De -- o.
  Laus __ ti -- bi, __ Do -- mi -- ne.
}

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \verseOne
  >>
  \layout {}
  \midi {}
}
