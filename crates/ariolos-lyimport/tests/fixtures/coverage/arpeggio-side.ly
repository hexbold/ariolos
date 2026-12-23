% expect: music.side
% what: \arpeggio
\version "2.26.0"
\language "english"

\header { title = "arpeggio-side" tagline = ##f }

% An arpeggio with a side.

mel.1 = { <c'' e'' g''>1^\arpeggio }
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
