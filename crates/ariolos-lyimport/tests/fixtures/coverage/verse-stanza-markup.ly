% expect: lyrics.form
% what: lyrics:stanza
\version "2.26.0"
\language "english"

\header { title = "verse-stanza-markup" tagline = ##f }

% A verse number written as markup.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''1 }

words = \lyricmode { \set stanza = \markup { "1." } Sing a -- long now ah }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \words
  >>
  \layout {}
  \midi {}
}
