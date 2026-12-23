\version "2.26.0"
\language "english"

\header { title = "Underscores" tagline = ##f }

% A lone _ skips a note; inside an unquoted syllable _ prints a space, inside quotes an underscore.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 g''2 }

verseOne = \lyricmode { la _ li_la "a_b" lu lo }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
  >>
  \layout {}
  \midi {}
}
