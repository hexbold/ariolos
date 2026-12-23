\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

% ==================== MELODY ====================
% The tune, sung.
% --- Verse ---
% === BAR 1 === C: I
mel.1 = { c''1 }
% === BAR 2 === G: V
mel.2 = { d''1 }
% --- Chorus ---
% === BAR 3 === F: IV
mel.3 = { f''1 }

% ==================== BASS ====================
% --- Verse (the bass
%     enters at once) ---
% === BAR 1 === the root
bass.1 = { c1 }
% === BAR 2 === G: V
bass.2 = { g,1 }
% --- Chorus ---
% === BAR 3 === F: IV
bass.3 = { f,1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }
bassline = { \clef bass \key c \major \time 4/4 \bass.1 | \bass.2 | \bass.3 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \melody
    \new Staff \with { midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
