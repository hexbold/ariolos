\version "2.26.0"
\language "english"

\header { title = "Repeat" tagline = ##f }

% A verse over a repeat with two endings: the syllables follow the written notes once, ending by ending.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 g''2 }
mel.3 = { a''2 g''2 }
mel.4 = { c''1 }

verseOne = \lyricmode { Round and round we go a -- gain, and home }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | } \alternative { { \mel.2 | } { \mel.3 | } } \mel.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
  >>
  \layout {}
  \midi {}
}
