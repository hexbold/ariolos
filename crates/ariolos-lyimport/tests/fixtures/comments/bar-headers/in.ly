\version "2.26.0"
\language "english"

\header {
  title = "Bar Headers"
  tagline = ##f
}

% ============================================================================
%                         COMPOSITION NOTES
% ============================================================================
% Style:       Test
% Form:        Three bars
% ============================================================================

% === BAR 1 === C major: I
mel.1 = { c''4 d''4 e''2 }

% === BAR 2 ===
mel.2 = { g''2 e''2 }

% === TAKT 3 === C-Dur: I
mel.3 = { c''1 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
