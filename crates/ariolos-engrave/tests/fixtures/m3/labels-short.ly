\version "2.26.0"
\language "english"

\header { title = "Long and Short Names" tagline = ##f }

% Names of different widths, ungrouped: the first system indented by the widest long name, later systems by the widest short name.

cbsn.1 = { c,2 g,2 }
fl.1 = { c''4 e''4 g''4 e''4 }
vc.1 = { g4. e8 c2 }

cbsn.2 = { f,4 a,4 c4 a,4 }
fl.2 = { f''8 a''8 c'''8 a''8 f''4 c'''4 }
vc.2 = { f2 c'2 }

cbsn.3 = { g,2 d2 }
fl.3 = { g''4 b''4 d'''4 b''4 }
vc.3 = { d'4. b8 g2 }

cbsn.4 = { c,4 e,4 g,4 e,4 }
fl.4 = { c''8 e''8 g''8 e''8 c''4 g''4 }
vc.4 = { c2 g2 }

cbsn.5 = { a,2 e2 }
fl.5 = { a''4 c'''4 e'''4 c'''4 }
vc.5 = { e'4. c'8 a2 }

cbsn.6 = { d,4 f,4 a,4 f,4 }
fl.6 = { d''8 f''8 a''8 f''8 d''4 a''4 }
vc.6 = { d2 a2 }

cbsn.7 = { g,2 d2 }
fl.7 = { g''4 b''4 d'''4 b''4 }
vc.7 = { d'4. b8 g2 }

cbsn.8 = { c,4 e,4 g,4 e,4 }
fl.8 = { c''8 e''8 g''8 e''8 c''4 g''4 }
vc.8 = { c2 g2 }

cbsn.9 = { f,2 c2 }
fl.9 = { f''4 a''4 c'''4 a''4 }
vc.9 = { c'4. a8 f2 }

cbsn.10 = { g,4 b,4 d4 b,4 }
fl.10 = { g''8 b''8 d'''8 b''8 g''4 d'''4 }
vc.10 = { g2 d'2 }

cbsn.11 = { e,2 b,2 }
fl.11 = { e''4 g''4 b''4 g''4 }
vc.11 = { b4. g8 e2 }

cbsn.12 = { c,4 e,4 g,4 e,4 }
fl.12 = { c''8 e''8 g''8 e''8 c''4 g''4 }
vc.12 = { c2 g2 }

cbsn.13 = { c,2 g,2 }
fl.13 = { c''4 e''4 g''4 e''4 }
vc.13 = { g4. e8 c2 }

cbsn.14 = { f,1 }
fl.14 = { f''1 }
vc.14 = { f1 }

cbsn = {
  \clef bass \key c \major \time 4/4
  \cbsn.1 | \cbsn.2 | \cbsn.3 | \cbsn.4 | \cbsn.5 | \cbsn.6 | \cbsn.7 | \cbsn.8 | \cbsn.9 | \cbsn.10 | \cbsn.11 | \cbsn.12 | \cbsn.13 | \cbsn.14 | \bar "|."
}
fl = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 | \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 | \fl.13 | \fl.14 | \bar "|."
}
vc = {
  \clef bass \key c \major \time 4/4
  \vc.1 | \vc.2 | \vc.3 | \vc.4 | \vc.5 | \vc.6 | \vc.7 | \vc.8 | \vc.9 | \vc.10 | \vc.11 | \vc.12 | \vc.13 | \vc.14 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Contrabassoon" shortInstrumentName = "Cbsn." midiInstrument = "bassoon" } \cbsn
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Violoncello" shortInstrumentName = "Vc." midiInstrument = "cello" } \vc
  >>
  \layout {}
  \midi {}
}
