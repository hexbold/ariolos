\version "2.26.0"
\language "english"

\header {
  title = "Repeated Bars"
  tagline = ##f
}

% verse
mel.1 = { a'2 c''2   }
gtr.1 = { <a c' e'>1 }

mel.2 = { b'2 g'2   }
gtr.2 = { <g b d'>1 }

mel.3 = { c''2 e''2  }
gtr.3 = { <a c' e'>1 }

mel.4 = { a'1       }
gtr.4 = { <g b d'>1 }

melody = { \clef treble \key a \minor \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \bar "|." }

guitar = { \clef treble \key a \minor \time 4/4 \gtr.1 | \gtr.2 | \gtr.3 | \gtr.4 | \bar "|." }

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
