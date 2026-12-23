% expect: L3.text_only
% what: \fermataMarkup
\version "2.26.0"
\language "english"

\header { title = "fermata-markup" tagline = ##f }

% A fermata on a whole-bar rest in a spelling that LilyPond 2.26 does not define: the bar
% cannot be read note by note.

mel.1 = { R1\fermataMarkup }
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
