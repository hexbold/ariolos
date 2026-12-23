\version "2.26.0"
\language "english"

\header { title = "Piano Labels" tagline = ##f }

% Violin and piano: the piano's name centred on its two staves, the brace between name and staves.

vln.1 = { c''4 e''4 g''4 e''4 }
upper.1 = { c'8 e'8 g'8 e'8 c'4 g'4 }
lower.1 = { c2 g2 }

vln.2 = { c'''4. a''8 f''2 }
upper.2 = { f'4 a'4 c''4 a'4 }
lower.2 = { f4 a4 c'4 a4 }

vln.3 = { g''2 d'''2 }
upper.3 = { g'8 b'8 d''8 b'8 g'4 d''4 }
lower.3 = { g2 d'2 }

vln.4 = { c''4 e''4 g''4 e''4 }
upper.4 = { c'4 e'4 g'4 e'4 }
lower.4 = { c4 e4 g4 e4 }

vln.5 = { e'''4. c'''8 a''2 }
upper.5 = { a'8 c''8 e''8 c''8 a'4 e''4 }
lower.5 = { a2 e'2 }

vln.6 = { d''2 a''2 }
upper.6 = { d'4 f'4 a'4 f'4 }
lower.6 = { d4 f4 a4 f4 }

vln.7 = { g''4 b''4 d'''4 b''4 }
upper.7 = { g'8 b'8 d''8 b'8 g'4 d''4 }
lower.7 = { g2 d'2 }

vln.8 = { g''4. e''8 c''2 }
upper.8 = { c'4 e'4 g'4 e'4 }
lower.8 = { c4 e4 g4 e4 }

vln.9 = { f''2 c'''2 }
upper.9 = { f'8 a'8 c''8 a'8 f'4 c''4 }
lower.9 = { f2 c'2 }

vln.10 = { g''4 b''4 d'''4 b''4 }
upper.10 = { g'4 b'4 d''4 b'4 }
lower.10 = { g4 b4 d'4 b4 }

vln.11 = { b''4. g''8 e''2 }
upper.11 = { e'8 g'8 b'8 g'8 e'4 b'4 }
lower.11 = { e2 b2 }

vln.12 = { c''1 }
upper.12 = { c'1 }
lower.12 = { c1 }

vln = {
  \clef treble \key c \major \time 4/4
  \vln.1 | \vln.2 | \vln.3 | \vln.4 | \vln.5 | \vln.6 | \vln.7 | \vln.8 | \vln.9 | \vln.10 | \vln.11 | \vln.12 | \bar "|."
}
upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \upper.6 | \upper.7 | \upper.8 | \upper.9 | \upper.10 | \upper.11 | \upper.12 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \lower.6 | \lower.7 | \lower.8 | \lower.9 | \lower.10 | \lower.11 | \lower.12 | \bar "|."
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
