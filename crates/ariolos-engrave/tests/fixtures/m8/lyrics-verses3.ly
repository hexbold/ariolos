\version "2.26.0"
\language "english"

\header { title = "Three verses" tagline = ##f }

% Three verses under one staff, top to bottom.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }

verseOne = \lyricmode { One two three four five six }
verseTwo = \lyricmode { Sev -- en eight nine e -- lev }
verseThree = \lyricmode { Twelve thir -- teen four -- teen fif }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
    \new Lyrics \lyricsto "mel" \verseTwo
    \new Lyrics \lyricsto "mel" \verseThree
  >>
  \layout {}
  \midi {}
}
