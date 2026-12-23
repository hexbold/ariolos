\version "2.26.0"
\language "english"

\header { title = "Pickup" tagline = ##f }

% A verse that starts on a pickup.
mel.0 = { g'4 }
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 r2 }

verseOne = \lyricmode { And now the sun is high }

mel = {
  \clef treble \key c \major \time 4/4 \partial 4
  \mel.0 | \mel.1 | \mel.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
  >>
  \layout {}
  \midi {}
}
