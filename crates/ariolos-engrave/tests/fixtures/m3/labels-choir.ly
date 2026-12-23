\version "2.26.0"
\language "english"

\header { title = "Choir Labels" tagline = ##f }

% Choir of four staves: bracket, bar lines through each staff only, names centred on their staves.

sop.1 = { c''2 g''2 }
alt.1 = { c'4 e'4 g'4 e'4 }
ten.1 = { c'2 g'2 }
bas.1 = { c1 }

sop.2 = { f''4 a''4 c'''4 a''4 }
alt.2 = { f'2 c''2 }
ten.2 = { a'2 f'4 c''4 }
bas.2 = { f2 c'2 }

sop.3 = { g''2 d'''2 }
alt.3 = { g'4 b'4 d''4 b'4 }
ten.3 = { g'2 d''2 }
bas.3 = { g1 }

sop.4 = { c''4 e''4 g''4 e''4 }
alt.4 = { c'2 g'2 }
ten.4 = { e'2 c'4 g'4 }
bas.4 = { c2 g2 }

sop.5 = { a''2 e'''2 }
alt.5 = { a'4 c''4 e''4 c''4 }
ten.5 = { a'2 e''2 }
bas.5 = { a1 }

sop.6 = { d''4 f''4 a''4 f''4 }
alt.6 = { d'2 a'2 }
ten.6 = { f'2 d'4 a'4 }
bas.6 = { d2 a2 }

sop.7 = { g''2 d'''2 }
alt.7 = { g'4 b'4 d''4 b'4 }
ten.7 = { g'2 d''2 }
bas.7 = { g1 }

sop.8 = { c''4 e''4 g''4 e''4 }
alt.8 = { c'2 g'2 }
ten.8 = { e'2 c'4 g'4 }
bas.8 = { c2 g2 }

sop.9 = { f''2 c'''2 }
alt.9 = { f'4 a'4 c''4 a'4 }
ten.9 = { f'2 c''2 }
bas.9 = { f1 }

sop.10 = { g''4 b''4 d'''4 b''4 }
alt.10 = { g'2 d''2 }
ten.10 = { b'2 g'4 d''4 }
bas.10 = { g2 d'2 }

sop.11 = { e''2 b''2 }
alt.11 = { e'4 g'4 b'4 g'4 }
ten.11 = { e'2 b'2 }
bas.11 = { e1 }

sop.12 = { c''1 }
alt.12 = { c'1 }
ten.12 = { c'1 }
bas.12 = { c1 }

sop = {
  \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \sop.3 | \sop.4 | \sop.5 | \sop.6 | \sop.7 | \sop.8 | \sop.9 | \sop.10 | \sop.11 | \sop.12 | \bar "|."
}
alt = {
  \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \alt.3 | \alt.4 | \alt.5 | \alt.6 | \alt.7 | \alt.8 | \alt.9 | \alt.10 | \alt.11 | \alt.12 | \bar "|."
}
ten = {
  \clef "treble_8" \key c \major \time 4/4
  \ten.1 | \ten.2 | \ten.3 | \ten.4 | \ten.5 | \ten.6 | \ten.7 | \ten.8 | \ten.9 | \ten.10 | \ten.11 | \ten.12 | \bar "|."
}
bas = {
  \clef bass \key c \major \time 4/4
  \bas.1 | \bas.2 | \bas.3 | \bas.4 | \bas.5 | \bas.6 | \bas.7 | \bas.8 | \bas.9 | \bas.10 | \bas.11 | \bas.12 | \bar "|."
}

\score {
  \new ChoirStaff <<
    \new Staff \with { instrumentName = "Soprano" shortInstrumentName = "S." midiInstrument = "choir aahs" } \sop
    \new Staff \with { instrumentName = "Alto" shortInstrumentName = "A." midiInstrument = "choir aahs" } \alt
    \new Staff \with { instrumentName = "Tenor" shortInstrumentName = "T." midiInstrument = "choir aahs" } \ten
    \new Staff \with { instrumentName = "Bass" shortInstrumentName = "B." midiInstrument = "choir aahs" } \bas
  >>
  \layout {}
  \midi {}
}
