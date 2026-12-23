\version "2.26.0"
\language "english"

\header { title = "Two Voices" tagline = ##f }

\score {
  <<
    \new Staff \with { instrumentName = "Choir" shortInstrumentName = "Ch." midiInstrument = "choir aahs" } <<
      \new Voice = "soprano" { \voiceOne \clef treble \key c \major \time 4/4 e''2 d''2 | c''1 | d''1 | e''1 | }
      \new Voice = "alto" { \voiceTwo c''2 b'2 | g'1 | g'2 f'2 | g'1 | }
    >>
    \new Staff \with { instrumentName = "Organ" shortInstrumentName = "Org." midiInstrument = "church organ" } {
      \clef bass \key c \major \time 4/4
      << { g2( f2 | e1~ | e2) \tuplet 3/2 { d4 c4 b,4 } | } \\ { c1 | c1 | g,1 | } >>
      c1 |
    }
  >>
  \layout {}
  \midi {}
}
