% expect: music.unsupported
% what: \startGroup
\version "2.26.0"
\language "english"

\header { title = "post-command-unknown" tagline = ##f }

% A post command in no closed list.

mel.1 = { c''2\startGroup d''2\stopGroup }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
