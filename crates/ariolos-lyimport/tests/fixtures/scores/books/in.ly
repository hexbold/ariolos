\version "2.24.0"
\language "english"

\header {
  title = "Parts"
  tagline = ##f
}

vc.1 = { c4 d4 e4 f4 }
rh.1 = { e'2 g'2 }
lh.1 = { c2 g,2 }
vc.2 = { g1 }
rh.2 = { c''1 }
lh.2 = { c1 }

cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }
upper = { \clef treble \key c \major \time 4/4 \rh.1 | \rh.2 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lh.1 | \lh.2 | \bar "|." }

% === Full score ===
\book {
  \bookOutputName "parts-Score"
  \score {
    <<
      \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \cello
      \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
        \new Staff \upper
        \new Staff \lower
      >>
    >>
    \layout { }
    \midi { }
  }
}

% === Cello part ===
\book {
  \bookOutputName "parts-Cello"
  \header { instrument = "Cello" }
  \score {
    \new Staff \cello % the part
    \layout { }
  }
}

% === Piano part ===
\book {
  \bookOutputSuffix "piano"
  \score {
    \new PianoStaff << \new Staff \upper \new Staff \lower >>
    \layout { }
  }
}
