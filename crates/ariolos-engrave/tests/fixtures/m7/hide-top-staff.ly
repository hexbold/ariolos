\version "2.26.0"
\language "english"

\header { title = "Hide Top Staff" tagline = ##f }

% The piccolo, the top staff, rests after bar 4: the tempo change, the rehearsal mark, the volta brackets and the bar numbers go on the flute's staff.

picc.1 = { c''4 e''4 g''4 e''4 }
fl.1 = { g''4 f''4 e''4 d''4 }
ob.1 = { e'2 g'2 }

picc.2 = { f''4 a''4 c'''4 a''4 }
fl.2 = { c''2 g''2 }
ob.2 = { f'2 a'2 }

picc.3 = { g''4 f''4 e''4 d''4 }
fl.3 = { a''4 g''4 f''4 e''4 }
ob.3 = { d'2 g'2 }

picc.4 = { c''2 g''2 }
fl.4 = { d''4 e''4 f''4 g''4 }
ob.4 = { e'1 }

picc.5 = { R1 }
fl.5 = { c''4 e''4 g''4 e''4 }
ob.5 = { c'2 f'2 }

picc.6 = { R1 }
fl.6 = { f''4 a''4 c'''4 a''4 }
ob.6 = { b2 d'2 }

picc.7 = { R1 }
fl.7 = { g''4 f''4 e''4 d''4 }
ob.7 = { e'2 g'2 }

picc.8 = { R1 }
fl.8 = { c''2 g''2 }
ob.8 = { f'2 a'2 }

picc.9 = { R1 }
fl.9 = { a''4 g''4 f''4 e''4 }
ob.9 = { d'2 g'2 }

picc.10 = { R1 }
fl.10 = { d''4 e''4 f''4 g''4 }
ob.10 = { e'1 }

picc.11 = { R1 }
fl.11 = { c''4 e''4 g''4 e''4 }
ob.11 = { c'2 f'2 }

picc.12 = { R1 }
fl.12 = { f''4 a''4 c'''4 a''4 }
ob.12 = { b2 d'2 }

picc.13 = { R1 }
fl.13 = { g''4 f''4 e''4 d''4 }
ob.13 = { e'2 g'2 }

picc.14 = { R1 }
fl.14 = { c''2 g''2 }
ob.14 = { f'2 a'2 }

picc.15 = { R1 }
fl.15 = { a''4 g''4 f''4 e''4 }
ob.15 = { d'2 g'2 }

picc.16 = { R1 }
fl.16 = { d''4 e''4 f''4 g''4 }
ob.16 = { e'1 }

picc.17 = { R1 }
fl.17 = { c''4 e''4 g''4 e''4 }
ob.17 = { c'2 f'2 }

picc.18 = { R1 }
fl.18 = { f''4 a''4 c'''4 a''4 }
ob.18 = { b2 d'2 }

picc.19 = { R1 }
fl.19 = { g''4 f''4 e''4 d''4 }
ob.19 = { e'2 g'2 }

picc.20 = { R1 }
fl.20 = { c''2 g''2 }
ob.20 = { f'2 a'2 }

picc = {
  \clef treble \key c \major \time 4/4 \tempo "Allegro" 4 = 132
  \picc.1 | \picc.2 | \picc.3 | \picc.4 | \picc.5 | \picc.6 |
  \picc.7 | \picc.8 | \tempo "Più mosso" 4 = 120 \mark \default
    \picc.9 |
  \picc.10 | \picc.11 | \picc.12 |
  \repeat volta 2 { \picc.13 | \picc.14 | } \alternative { { \picc.15 | } { \picc.16 | } }
  \picc.17 | \picc.18 |
  \picc.19 | \picc.20 | \bar "|."
}
fl = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \fl.5 | \fl.6 |
  \fl.7 | \fl.8 | \fl.9 | \fl.10 | \fl.11 | \fl.12 |
  \repeat volta 2 { \fl.13 | \fl.14 | } \alternative { { \fl.15 | } { \fl.16 | } }
  \fl.17 | \fl.18 |
  \fl.19 | \fl.20 | \bar "|."
}
ob = {
  \clef treble \key c \major \time 4/4
  \ob.1 | \ob.2 | \ob.3 | \ob.4 | \ob.5 | \ob.6 |
  \ob.7 | \ob.8 | \ob.9 | \ob.10 | \ob.11 | \ob.12 |
  \repeat volta 2 { \ob.13 | \ob.14 | } \alternative { { \ob.15 | } { \ob.16 | } }
  \ob.17 | \ob.18 |
  \ob.19 | \ob.20 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Piccolo" shortInstrumentName = "Picc." midiInstrument = "piccolo" } \picc
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \fl
    \new Staff \with { instrumentName = "Oboe" shortInstrumentName = "Ob." midiInstrument = "oboe" } \ob
  >>
  \layout {}
  \midi {}
}
