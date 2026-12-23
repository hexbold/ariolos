\version "2.26.0"
\language "english"

\header {
  title = "Print Only"
  tagline = ##f
}

fl.1 = { c''4 d''4 e''4 f''4 }
vc.1 = { c2 g,2 }

fl.2 = { g''1 }
vc.2 = { c1 }

flute = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }
cello = { \clef bass \key c \major \time 4/4 \vc.1 | \vc.2 | \bar "|." }

\score {
  \new StaffGroup = "group" <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } { \stemDown \flute }
    \new Staff \with { instrumentName = "Cello" midiInstrument = "cello" } { \cello }
  >>
  \layout { }
  \header { piece = "I" }
}

\score {
  <<
    \new Staff \with { midiInstrument = "flute" } { \flute }
    \new Staff \with { midiInstrument = "cello" } { \cello }
  >>
  \midi { }
}
