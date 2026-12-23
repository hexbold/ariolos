\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% [fl, ob] 1-2 tacet
% [vln] 1-2 melody
% [vc] 1-2 bass
fl.1  = { R1   }
ob.1  = { R1   }
vln.1 = { c''1 }
vc.1  = { c1   }

fl.2  = { R1   }
ob.2  = { R1   }
vln.2 = { d''1 }
vc.2  = { g,1  }

% ======== FLUTE ========
flPart = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | }

% ======== OBOE ========
obPart = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | }

% ======== VIOLIN ========
vlnPart = { \clef treble \key c \major \time 4/4 \vln.1 | \vln.2 | }

% ======== CELLO ========
vcPart = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | }

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } \flPart
    \new Staff \with { midiInstrument = "oboe" } \obPart
    \new Staff \with { midiInstrument = "violin" } \vlnPart
    \new Staff \with { midiInstrument = "cello" } \vcPart
  >>
  \layout {}
  \midi {}
}
