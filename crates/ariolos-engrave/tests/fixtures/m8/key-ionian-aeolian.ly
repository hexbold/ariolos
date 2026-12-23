\version "2.26.0"
\language "english"

\header { title = "Ionian and aeolian" tagline = ##f }

% The modes ionian and aeolian: the signatures of the major and the minor key on the same tonic.
mel.1 = { d''4 cs''4 b'4 a'4 }
mel.2 = { c''4 b'4 a'4 g'4 }
mel.3 = { c''4 bf'4 af'4 g'4 }
mel.4 = { fs''4 e''4 d''4 cs''4 }

mel = {
  \clef treble \key d \ionian \time 4/4
  \mel.1 | \key a \aeolian \mel.2 | \key c \aeolian \mel.3 | \key fs \aeolian \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
