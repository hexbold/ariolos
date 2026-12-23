\version "2.26.0"
\language "english"

\header {
  title = "Same-line Comment"
  tagline = ##f
}

mel.1 = { c''2 d''2 }

mel.2 = { e''1 }

% the words
words = \lyricmode { Hel -- lo world }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \new Voice = "v" \melody
    \new Lyrics \lyricsto "v" \words
  >>
  \layout {}
  \midi {}
}
