% expect: lyrics.form
% what: lyrics:tilde
\version "2.26.0"
\language "english"

\header { title = "verse-elision-empty" tagline = ##f }

% Consecutive elision signs leave an empty text part.

mel.1 = { c''4 e''4 g''4 c''4 }

words = \lyricmode { che~~a sings a song }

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

