% expect: music.unsupported
% what: \cadenzaOn
\version "2.26.0"
\language "english"

\header { title = "cadenza" tagline = ##f }

% Unmetered music, switched on in the assembly.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \cadenzaOn \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
