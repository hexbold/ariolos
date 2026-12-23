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

% [fl] C major: I (theme)
% [vc, bsn] C major: I
% [vc] Cello: the root
fl.1  = { c''4 d''4 e''4 f''4 }
vc.1  = { c1                  }
bsn.1 = { c1                  }

% [fl, bsn] G major: V7
% [vc] G major: V
fl.2  = { g''2 f''2 }
vc.2  = { g,1       }
bsn.2 = { b,1       }

% [fl, bsn] C major: I
% [vc] C major: I (end)
% [vc] open strings only
fl.3  = { e''1 }
vc.3  = { c1   }
bsn.3 = { c1   }

% ==================== ASSEMBLY ====================
% ==================== FLUTE ====================
flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \fl.3 | \bar "|." }

% ==================== CELLO ====================
cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \vc.3 | \bar "|." }

% ----------------------------------
% BASSOON
% doubles the cello
% ----------------------------------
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
