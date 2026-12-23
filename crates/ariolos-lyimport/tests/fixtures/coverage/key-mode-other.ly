% expect: music.unsupported
% what: key:mode
\version "2.26.0"
\language "english"

\header { title = "key-mode-other" tagline = ##f }

% A mode the Ariolos engraver does not read.

mel.1 = { c''1 }
mel.2 = { d''1 }

mel = {
  \clef treble \key c \freygish \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
