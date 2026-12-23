\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% COMPOSITION NOTES
% Style: song

% ===== Written in Oct 2026 for Anna's birthday =====

mel.1 = { c''1 }
vc.1  = { c1   }

mel.2 = { d''1 }
vc.2  = { g,1  }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | }

% ---------------------------
% Cello enters with the theme
% ---------------------------
cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \melody
    \new Staff \with { midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
