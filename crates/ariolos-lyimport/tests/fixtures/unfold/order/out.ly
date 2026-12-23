\version "2.26.0"
\language "english"

\header {
  title = "Bars Out of Order"
  tagline = ##f
}

mel.1 = { c'1      }
gtr.1 = { <c e g>1 }

mel.2 = { f'4 g'4 a'2 }
gtr.2 = { <f a c'>1   }

mel.3 = { g'2 f'2  }
gtr.3 = { <c e g>1 }

mel.4 = { f'4 g'4 a'2 }
gtr.4 = { <f a c'>1   }

mel.5 = { g'2 f'2  }
gtr.5 = { <c e g>1 }

melody = { \clef treble \key f \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|." }

guitar = { \clef treble \key f \major \time 4/4 \gtr.1 | \gtr.2 | \gtr.3 | \gtr.4 | \gtr.5 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Voice" shortInstrumentName = "V." midiInstrument = "choir aahs" } \melody
    \new Staff \with {
      instrumentName = "Guitar"
      shortInstrumentName = "Gtr."
      midiInstrument = "acoustic guitar (nylon)"
    } \guitar
  >>
  \layout {}
  \midi {}
}
