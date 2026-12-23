\version "2.26.0"
\language "english"
\header { title = "T" tagline = ##f }

% === BAR 1 === Verse starts (after the intro bars 17-18)
mel.1 = { c''1 }
% === BAR 2 === like bar 1, see bar 17
mel.2 = { d''1 }
% --- Intro (bars 17-18), 2 bars of 4/4, rehearsal 17 ---
% === BAR 17 === Intro, bar 17 of the sketch from 17.10.2026; bars 17–18 rise
% Takt 17: Auftakt-Gefühl, T. 17 leise; bar 17's top note; bar 17.
mel.17 = { e''1 }
% === BAR 18 === bar 18 then bar 1
mel.18 = { f''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.17 | \mel.18 | \mel.1 | \mel.2 | }

\score {
  \new Staff \with { midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
