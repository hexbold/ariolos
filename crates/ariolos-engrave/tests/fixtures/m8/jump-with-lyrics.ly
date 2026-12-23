\version "2.26.0"
\language "english"

\header { title = "jump with lyrics" tagline = ##f }

% A jump below a staff with lyrics: under the lyrics.
mel.1 = { c''4 d''4 e''4 f''4 }
mel.2 = { g''2 e''2 }
mel.3 = { d''4 c''4 b'4 a'4 }
mel.4 = { g'1 }

verseOne = \lyricmode { la la la la la la la la la la la }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \jump "D.C." \mel.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "voice oohs" } << \new Voice = "mel" \mel >>
    \new Lyrics \lyricsto "mel" \verseOne
  >>
  \layout {}
  \midi {}
}
