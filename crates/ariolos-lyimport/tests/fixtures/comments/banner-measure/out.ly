\version "2.26.0"
\language "english"

\header {
  title = "Intro"
  tagline = ##f
}

%=========================== INTRO (1-2) ===========================
% C major: I
mel.1   = { r1          }
pno.1   = { <c' e' g'>1 }
brass.1 = { R1          }

% C major: V
mel.2   = { r1         }
pno.2   = { <b d' g'>1 }
brass.2 = { R1         }

%=========================== VERSE (3-4) ===========================
% C major: I
mel.3   = { c''1        }
pno.3   = { <c' e' g'>1 }
brass.3 = { c'1         }

mel.4   = { c''1        }
pno.4   = { <c' e' g'>1 }
brass.4 = { c'1         }

%=========================== MODULATION (5) ===========================
% Takt 5 = G7, then the verse again.
% C major: V7
mel.5   = { d''1       }
pno.5   = { <b d' f'>1 }
brass.5 = { b1         }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | }

piano = { \clef treble \key c \major \time 4/4 \pno.1 | \pno.2 | \pno.3 | \pno.4 | \pno.5 | }

%=========================== BRASS ===========================
brassPart = { \clef treble \key c \major \time 4/4 \brass.1 | \brass.2 | \brass.3 | \brass.4 | \brass.5 | }

\score {
  <<
    \new Staff \with { instrumentName = "Voice" midiInstrument = "choir aahs" } \melody
    \new Staff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } \piano
    \new Staff \with { instrumentName = "Brass" midiInstrument = "trumpet" } \brassPart
  >>
  \layout {}
  \midi {}
}
