\version "2.26.0"
\language "english"

\header { title = "Grace Notes" tagline = ##f }

% Single and beamed grace notes of all three kinds, with accidentals, ledger lines, chords and a second staff.

upper.1 = { \grace { d''8 } c''4 \acciaccatura { fs''8 } g''4 \appoggiatura { bf'8 } a'4 \grace { g'16 } f'4 }
lower.1 = { c4 e4 f4 a4 }

upper.2 = { \grace { c''16 d''16 } e''4 \acciaccatura { a'16 b'16 cs''16 } d''4 \appoggiatura { ef''16 d''16 } c''2 }
lower.2 = { <c g>2 <f a>2 }

upper.3 = { c''8 \acciaccatura { b'8 } c''8 e''8 \grace { f''32 e''32 ds''32 e''32 } g''8 c'''2 }
lower.3 = { e2 \acciaccatura { b,8 } c2 }

upper.4 = { \acciaccatura { c'''8 } b''4 \acciaccatura { <c'' e''>8 } <b' d''>4 \appoggiatura { a4 } g4 \grace { gs'16 a'16 } b'4 }
lower.4 = { g,4 \grace { a,16 b,16 } c4 d2 }

upper.5 = { \acciaccatura { e'8 } d'2 \grace { f'''16 e'''16 } d'''2 }
lower.5 = { g,1 }

upper = {
  \clef treble \key c \major \time 4/4
  \upper.1 | \upper.2 | \upper.3 | \upper.4 | \upper.5 | \bar "|."
}
lower = {
  \clef bass \key c \major \time 4/4
  \lower.1 | \lower.2 | \lower.3 | \lower.4 | \lower.5 | \bar "|."
}

\score {
  \new PianoStaff \with { midiInstrument = "acoustic grand" } <<
    \new Staff \upper
    \new Staff \lower
  >>
  \layout {}
  \midi {}
}
