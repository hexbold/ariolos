\version "2.26.0"
\language "english"

\header { title = "Grace notes" tagline = ##f }

% Grace notes take no syllable.
mel.1 = { c''4 \grace { d''16 } c''4 \acciaccatura { e''8 } d''4 \appoggiatura { f''8 } e''4 }
mel.2 = { g''1 }

verseOne = \lyricmode { one two three four five }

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
