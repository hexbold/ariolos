\version "2.26.0"
\language "english"

\header {
  title = "T"
  tagline = ##f
}

% [ob] tacet
fl.1    = { c''1 }
ob.1    = { R1   }
cello.1 = { c1   }

% [fl, ob] tacet
fl.2    = { R1 }
ob.2    = { R1 }
cello.2 = { c1 }

% ==== FLUTE ====
flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | }

% ==== OBOE ====
oboe = { \clef treble \key c \major \time 4/4 \ob.1 | \ob.2 | }

% ==== CELLO ====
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
