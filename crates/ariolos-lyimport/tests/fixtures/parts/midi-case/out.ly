\version "2.26.0"
\language "english"

\header {
  title = "Instrument Case"
  tagline = ##f
}

vn.1 = { e''4 g''4 c'''2 }
vc.1 = { c4   g4   c'2   }
rh.1 = { e'4  g'4  c''2  }
lh.1 = { c4   g,4  c2    }

violin = { \clef treble \key c \major \time 4/4 \vn.1 | \bar "|." }

cello = { \clef bass \key c \major \time 4/4 \vc.1 | \bar "|." }

upper = { \clef treble \key c \major \time 4/4 \rh.1 | \bar "|." }

lower = { \clef bass \key c \major \time 4/4 \lh.1 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Violin" midiInstrument = "violin" } \violin
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } \cello
    \new PianoStaff \with { instrumentName = "Piano" midiInstrument = "electric grand" } <<
      \new Staff \upper
      \new Staff \lower
    >>
  >>
  \layout {}
  \midi {}
}
