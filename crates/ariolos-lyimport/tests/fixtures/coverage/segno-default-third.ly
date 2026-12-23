% expect: music.unsupported
% what: segno:third
\version "2.26.0"
\language "english"

\header { title = "segno-default-third" tagline = ##f }

% The \default after \segnoMark 2 is the third segno.

mel.1 = { c''1 }
mel.2 = { d''1 }
mel.3 = { e''1 }
mel.4 = { f''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \segnoMark 2 \mel.2 | \segnoMark \default \mel.3 | \mel.4 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
