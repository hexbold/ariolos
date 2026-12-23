\version "2.26.0"
\language "english"

\header {
  title = "Nested Slur in a Song"
  tagline = ##f
}

% A slur opened while one is open, in a voice with lyrics: LilyPond holds the melisma by its
% one slur, our tools by every `(`, so the slur stays as written and is refused.
mel.1 = { c''4( d''4( e''4 f''4) }
mel.2 = { g''2 e''2 }

words = \lyricmode { Sing a long now }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "melody" \melody >>
    \new Lyrics \lyricsto "melody" \words
  >>
  \layout {}
  \midi {}
}
