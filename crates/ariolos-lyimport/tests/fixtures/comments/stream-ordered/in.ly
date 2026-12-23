\version "2.26.0"
\language "english"

\header {
  title = "Stream Ordered"
  tagline = ##f
}

% ============================================================================
%                         COMPOSITION NOTES
% ============================================================================
% Style:       Test
% Form:        Three bars, each instrument's bars in a section of their own
% ============================================================================

% ==================== FLUTE ====================

% === BAR 1 === C major: I (theme)
fl.1 = { c''4 d''4 e''4 f''4 }

% === BAR 2 === G major: V7
fl.2 = { g''2 f''2 }

% === BAR 3 === C major: I
fl.3 = { e''1 }

% ==================== CELLO ====================
% === BAR 1 === C major: I
% Cello: the root
vc.1 = { c1 }

% === BAR 2 === G major: V
vc.2 = { g,1 }

% === BAR 3 === C major: I (end)
% open strings only
vc.3 = { c1 }

% ----------------------------------
% BASSOON
% doubles the cello
% ----------------------------------
% === BAR 1 === C major: I
bsn.1 = { c1 }

% === BAR 2 === G major: V7
bsn.2 = { b,1 }

% === BAR 3 === C major: I
bsn.3 = { c1 }

% ==================== ASSEMBLY ====================
flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \fl.3 | \bar "|." }

cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \vc.3 | \bar "|." }

bassoon = { \clef bass \key c \major \time 4/4 \bsn.1 | \bsn.2 | \bsn.3 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flute
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \cello
    \new Staff \with { instrumentName = "Bassoon" shortInstrumentName = "Bsn." midiInstrument = "bassoon" } \bassoon
  >>
  \layout {}
  \midi {}
}
