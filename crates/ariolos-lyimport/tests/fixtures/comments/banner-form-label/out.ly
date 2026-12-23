\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% --- Verse ---
% [mel] C: I
% [bass] --- Verse (the bass
% [bass]     enters at once) ---
% [bass] the root
mel.1  = { c''1 }
bass.1 = { c1   }

% G: V
mel.2  = { d''1 }
bass.2 = { g,1  }

% --- Chorus ---
% F: IV
mel.3  = { f''1 }
bass.3 = { f,1  }

% ==================== MELODY ====================
% The tune, sung.
melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | }

% ==================== BASS ====================
bassline = { \clef bass \key c \major \time 4/4 \bass.1 | \bass.2 | \bass.3 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \melody
    \new Staff \with { midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
