\version "2.24.0"
\language "english"
\header { title = "T" tagline = ##f }

% ==== FLUTE ====
fl.1 = { c''1 }
% === BAR 2 === tacet
fl.2 = { R1 }

% ==== OBOE ====
% === BAR 1 === tacet
ob.1 = { R1 }
% === BAR 2 === tacet
ob.2 = { R1 }

% ==== CELLO ====
cello.1 = { c1 }
cello.2 = { c1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | }
oboe = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | }
cello = { \clef bass \key c \major \time 4/4 \cello.1 | \cello.2 | }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
    \new Staff \with { instrumentName = "Oboe" midiInstrument = "oboe" } \oboe
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
