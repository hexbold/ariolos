% expect: lyrics.form
% what: \markup
\version "2.26.0"
\language "english"

\header { title = "verse-markup" tagline = ##f }

% Markup inside a verse.

mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''1 }

words = \lyricmode { Sing a -- long \markup { \italic "now" } ah }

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
