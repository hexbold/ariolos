\version "2.26.0"
\language "english"

\header {
  title = "SATB"
  tagline = ##f
}

staffA.1 = { d''4 e''4  }
staffB.1 = { b'4  cs''4 }
t.1      = { g4   g4    }
staffC.1 = { g,4  a,4   }

staffA.2 = { fs''2 }
staffB.2 = { d''2  }
t.2      = { a2    }
staffC.2 = { d2    }

staffA = { \clef treble \key c \major \time 2/4 \staffA.1 | \staffA.2 | }

staffB = { \clef treble \key c \major \time 2/4 \staffB.1 | \staffB.2 | }

t = { \clef "treble_8" \key c \major \time 2/4 \t.1 | \t.2 | }

staffC = { \clef bass \key c \major \time 2/4 \staffC.1 | \staffC.2 | }

\score {
  \new ChoirStaff <<
    \new Staff \with { instrumentName = "S" midiInstrument = "acoustic grand" } \staffA
    \new Staff \with { instrumentName = "A" midiInstrument = "acoustic grand" } \staffB
    \new Staff \with { instrumentName = "T" midiInstrument = "acoustic grand" } \t
    \new Staff \with { instrumentName = "B" midiInstrument = "acoustic grand" } \staffC
  >>
  \layout {}
  \midi {}
}
