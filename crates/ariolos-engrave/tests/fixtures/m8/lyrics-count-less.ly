\version "2.26.0"
\language "english"

\header { title = "Fewer syllables" tagline = ##f }

% A verse with fewer syllables than its voice has notes.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''1 }

verseOne = \lyricmode { one two three }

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
