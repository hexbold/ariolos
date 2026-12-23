% expect: lyrics.form
% what: lyrics:stanza
\version "2.26.0"
\language "english"

\header { title = "verse-stanza-dangling" tagline = ##f }

% A stanza label needs a following nonempty syllable.

mel.1 = { c''4 e''4 g''4 c''4 }

words = \lyricmode { Sing a \set stanza = "2." _ _ }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 80
  \mel.1 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "choir aahs" } \new Voice = "mel" \mel
    \new Lyrics \lyricsto "mel" \words
  >>
  \layout {}
  \midi {}
}

