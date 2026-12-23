\version "2.26.0"
\language "english"

\header { title = "Fixture" tagline = ##f }

vln.1 = { d''4 g''4 b''4 }
upper.1 = { <g' b'>2 d''4 }
lower.1 = { g2. }

vln.2 = { a''2 fs''4 }
upper.2 = { <fs' a'>2 d''4 }
lower.2 = { d2 d'4 }

vln.3 = { e''4 g''8 fs''8 e''4 }
upper.3 = { <e' g'>2 c''4 }
lower.3 = { c2 e4 }

vln.4 = { g''2. }
upper.4 = { <g' b'>2. }
lower.4 = { g,2. }

vln = {
  \clef treble \key g \major \time 3/4
  \vln.1 | \vln.2 | \vln.3 | \vln.4 | \bar "|."
}
upper = {
  \clef treble \key g \major \time 3/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \bar "|."
}
lower = {
  \clef bass \key g \major \time 3/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Violin" shortInstrumentName = "Vln." midiInstrument = "violin" } \vln
    \new PianoStaff \with { instrumentName = "Piano" shortInstrumentName = "Pno." midiInstrument = "acoustic grand" } <<
      \new Staff \upper
      \new Staff \lower
    >>
  >>
  \layout {}
  \midi {}
}
