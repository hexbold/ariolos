\version "2.26.0"
\language "english"

\header { title = "Music in the Score" tagline = ##f }

\score {
  <<
    \new Staff = "violin" \with { instrumentName = "Violin" shortInstrumentName = "Vn." midiInstrument = "violin" } {
      \clef treble \key d \major \time 3/4
      d''4 e''4 fs''4 | a''2. | \bar "|."
    }
    \new Staff \with { instrumentName = "Viola" shortInstrumentName = "Va." midiInstrument = "viola" } {
      \clef alto \key d \major \time 3/4
      a'2 d'4 | cs'2. |
    }
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } {
      \clef bass \key d \major \time 3/4
      d2. | a,2. |
    }
  >>
  \layout {}
  \midi {}
}
