\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 17 === Intro, see bars 17 and 18
mel.17 = { c''1 }
% === BAR 18 === answers bar 17 (measures 17-18 form one phrase)
mel.18 = { d''1 }
% === BAR 1 === Verse; like bar 17, also m. 18
mel.1 = { e''1 }
mel.2 = { f''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.17 | \mel.18 | \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
