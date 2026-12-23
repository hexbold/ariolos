% expect: music.unsupported
% what: key:accidentals
\version "2.26.0"
\language "english"

\header { title = "key-8sharps" tagline = ##f }

% A key with eight sharps.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key gs \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
