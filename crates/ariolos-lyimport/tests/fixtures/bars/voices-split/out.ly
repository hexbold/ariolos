\version "2.26.0"
\language "english"

\header {
  title = "Two Voices"
  tagline = ##f
}

soprano.1 = { e''2 d''2                  }
alto.1    = { c''2 b'2                   }
organ.1   = { << { g2( f2 } \\ { c1 } >> }

soprano.2 = { c''1                    }
alto.2    = { g'1                     }
organ.2   = { << { e1~ } \\ { c1 } >> }

soprano.3 = { d''1                                               }
alto.3    = { g'2 f'2                                            }
organ.3   = { << { e2) \tuplet 3/2 { d4 c4 b,4 } } \\ { g,1 } >> }

soprano.4 = { e''1 }
alto.4    = { g'1  }
organ.4   = { c1   }

soprano = {
  \voiceOne \clef treble \key c \major \time 4/4
  \soprano.1 | \soprano.2 | \soprano.3 | \soprano.4 |
}

alto = { \voiceTwo \clef treble \key c \major \time 4/4 \alto.1 | \alto.2 | \alto.3 | \alto.4 | }

organ = { \clef bass \key c \major \time 4/4 \organ.1 | \organ.2 | \organ.3 | \organ.4 | }

\score {
  <<
    \new Staff \with { instrumentName = "Choir" shortInstrumentName = "Ch." midiInstrument = "choir aahs" } <<
      \new Voice = "soprano" \soprano
      \new Voice = "alto" \alto
    >>
    \new Staff \with { instrumentName = "Organ" shortInstrumentName = "Org." midiInstrument = "church organ" } \organ
  >>
  \layout {}
  \midi {}
}
