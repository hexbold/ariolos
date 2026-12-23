\version "2.26.0"
\language "english"

\header {
  title = "Sections"
  tagline = ##f
}

% [fl, ob] Intro: tacet
% [hn] Intro: horn call
fl.1 = { R1      }
ob.1 = { R1      }
hn.1 = { c'2 g'2 }

% [fl] Tutti: melody an octave above (descant)
% [ob] Tutti: harmony a third below
% [hn] Tutti
fl.2 = { c'''1 }
ob.2 = { a''1  }
hn.2 = { c'1   }

% ==================== FLUTE ====================
% Flute: descant over the tutti only.
flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | }

% ==================== OBOE ====================
oboe = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | }

% ==================== HORN ====================
horn = { \clef treble \key c \major \time 4/4 \hn.1 | \hn.2 | }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
    \new Staff \with { instrumentName = "Oboe" midiInstrument = "oboe" } \oboe
    \new Staff \with { instrumentName = "Horn" midiInstrument = "french horn" } \horn
  >>
  \layout {}
  \midi {}
}
