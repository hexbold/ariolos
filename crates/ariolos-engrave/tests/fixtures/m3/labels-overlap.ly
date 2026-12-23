\version "2.26.0"
\language "english"

\header { title = "Percussion Labels" tagline = ##f }

% Overlapping labels: a named group of three named staves; LilyPond sets the group name over the middle staff's name.

timp.1 = { c,4 e,4 g,4 e,4 }
bd.1 = { c2 g2 }
cym.1 = { c''1 }

timp.2 = { f,2 c2 }
bd.2 = { f4 a4 c'4 a4 }
cym.2 = { f''2 c'''2 }

timp.3 = { g,4 b,4 d4 b,4 }
bd.3 = { g2 d'2 }
cym.3 = { g''1 }

timp.4 = { c,2 g,2 }
bd.4 = { c4 e4 g4 e4 }
cym.4 = { c''2 g''2 }

timp.5 = { a,4 c4 e4 c4 }
bd.5 = { a2 e'2 }
cym.5 = { a''1 }

timp.6 = { d,2 a,2 }
bd.6 = { d4 f4 a4 f4 }
cym.6 = { d''2 a''2 }

timp.7 = { g,4 b,4 d4 b,4 }
bd.7 = { g2 d'2 }
cym.7 = { g''1 }

timp.8 = { c,2 g,2 }
bd.8 = { c4 e4 g4 e4 }
cym.8 = { c''2 g''2 }

timp.9 = { f,4 a,4 c4 a,4 }
bd.9 = { f2 c'2 }
cym.9 = { f''1 }

timp.10 = { g,2 d2 }
bd.10 = { g4 b4 d'4 b4 }
cym.10 = { g''2 d'''2 }

timp.11 = { e,4 g,4 b,4 g,4 }
bd.11 = { e2 b2 }
cym.11 = { e''1 }

timp.12 = { c,1 }
bd.12 = { c1 }
cym.12 = { c''1 }

timp = {
  \clef bass \key c \major \time 4/4
  \timp.1 | \timp.2 | \timp.3 | \timp.4 | \timp.5 | \timp.6 | \timp.7 | \timp.8 | \timp.9 | \timp.10 | \timp.11 | \timp.12 | \bar "|."
}
bd = {
  \clef bass \key c \major \time 4/4
  \bd.1 | \bd.2 | \bd.3 | \bd.4 | \bd.5 | \bd.6 | \bd.7 | \bd.8 | \bd.9 | \bd.10 | \bd.11 | \bd.12 | \bar "|."
}
cym = {
  \clef treble \key c \major \time 4/4
  \cym.1 | \cym.2 | \cym.3 | \cym.4 | \cym.5 | \cym.6 | \cym.7 | \cym.8 | \cym.9 | \cym.10 | \cym.11 | \cym.12 | \bar "|."
}

\score {
  \new StaffGroup \with { instrumentName = "Percussion" shortInstrumentName = "Perc." } <<
    \new Staff \with { instrumentName = "Timpani" shortInstrumentName = "Timp." midiInstrument = "timpani" } \timp
    \new Staff \with { instrumentName = "Bass Drum" shortInstrumentName = "B.D." midiInstrument = "taiko drum" } \bd
    \new Staff \with { instrumentName = "Cymbals" shortInstrumentName = "Cym." midiInstrument = "reverse cymbal" } \cym
  >>
  \layout {}
  \midi {}
}
