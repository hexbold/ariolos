\version "2.26.0"
\language "english"

\header { title = "Four verses" tagline = ##f }

% Four verses under one staff, with hyphens and an extender.
mel.1 = { c''4 d''4 e''4( f''4) }
mel.2 = { g''2 e''2 }

verseOne = \lyricmode { A -- ve ma __ ri a }
verseTwo = \lyricmode { Glo -- ri -- a in ex }
verseThree = \lyricmode { Sanc -- tus sanc -- tus do }
verseFour = \lyricmode { Ky -- ri e lei son }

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
    \new Lyrics \lyricsto "mel" \verseFour
  >>
  \layout {}
  \midi {}
}
