\version "2.26.0"
\language "english"

\header {
  title = "One section"
  tagline = ##f
}

%=================== INTRO (1-2) ===================
% C: I
% Brass rest in the intro.
mel.1   = { r1          }
pno.1   = { <c' e' g'>1 }
brass.1 = { R1          }

% G: V
mel.2   = { g'1        }
pno.2   = { <b d' g'>1 }
brass.2 = { R1         }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \bar "|." }

piano = { \clef treble \key c \major \time 4/4 \pno.1 | \pno.2 | \bar "|." }

%=================== BRASS (chorale in the refrain) ===================
brassPart = { \clef treble \key c \major \time 4/4 \brass.1 | \brass.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Melody" midiInstrument = "flute" } \melody
    \new Staff \with { instrumentName = "Brass" midiInstrument = "brass section" } \brassPart
    \new Staff \with { instrumentName = "Piano" midiInstrument = "acoustic grand" } \piano
  >>
  \layout {}
  \midi {}
}
