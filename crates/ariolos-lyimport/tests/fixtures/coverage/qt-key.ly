% expect: music.unsupported
% what: bqf
\version "2.26.0"
\language "english"

\header { title = "qt-key" tagline = ##f }

% A key on a quarter-tone tonic, with quarter-tone notes.

mel.1 = { bqf'4 c''4 d''4 bqf'4 }
mel.2 = { c''1 }

mel = {
  \clef treble \key bqf \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
