\version "2.26.0"
\language "english"

\header { title = "Count in an ending" tagline = ##f }

% A repeat played three times inside the first ending of another: its count stands under the
% outer bracket, which clears it.
mel.1 = { c''4 e''4 g''4 e''4 }
mel.2 = { f''4 a''4 c'''4 a''4 }
mel.3 = { g''2 b''2 }
mel.4 = { c'''1 }
mel.5 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | } \alternative { { \repeat volta 3 { \mel.2 | } \mel.3 | } { \mel.4 | } }
  \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
