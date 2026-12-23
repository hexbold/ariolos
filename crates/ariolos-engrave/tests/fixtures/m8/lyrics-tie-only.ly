\version "2.26.0"
\language "english"

\header { title = "Ties" tagline = ##f }

% Tied notes take one syllable: the extender runs over the tie, and the syllable after it goes to the next note struck.
mel.1 = { c''2~ c''4 d''4 }
mel.2 = { e''4 f''4~ f''2 }
mel.3 = { g''1~ }
mel.4 = { g''2 r2 }

verseOne = \lyricmode { Long __ way to go __ home }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
  >>
  \layout {}
  \midi {}
}
