\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% Intro, see bars 1 and 2
mel.1 = { c''1 }

% answers bar 1 (measures 1-2 form one phrase)
mel.2 = { d''1 }

% Verse; like bar 1, also m. 2
mel.3 = { e''1 }

mel.4 = { f''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
