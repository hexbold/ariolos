\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% --- Intro (bars 1-2), 2 bars of 4/4, rehearsal 17 ---
% Intro, bar 1 of the sketch from 17.10.2026; bars 1–2 rise
% Takt 1: Auftakt-Gefühl, T. 1 leise; bar 1's top note; bar 1.
mel.1 = { e''1 }

% bar 2 then bar 3
mel.2 = { f''1 }

% Verse starts (after the intro bars 1-2)
mel.3 = { c''1 }

% like bar 3, see bar 1
mel.4 = { d''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
