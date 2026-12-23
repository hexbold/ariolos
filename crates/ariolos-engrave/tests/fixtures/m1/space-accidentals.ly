\version "2.26.0"
\language "english"

\header { title = "Dense Accidentals" tagline = ##f }

% An accidental before almost every note: the wider gaps must not make the bar uneven.

mel.1 = { cs''8 ds''8 es''8 fs''8 gs''8 as''8 bs''8 cs'''8 }
mel.2 = { cf''8 df''8 ef''8 ff''8 gf''8 af''8 bf''8 cf'''8 }
mel.3 = { c''8 cs''8 c''8 cf''8 c''8 css''8 c''8 cff''8 }
mel.4 = { e''4 ef''4 e''4 es''4 }
mel.5 = { fs''8. gs''16 as''8. bs''16 cs'''8. ds'''16 es'''8. fs'''16 }
mel.6 = { <c'' e''>8 <cs'' es''>8 <c'' e''>8 <cf'' ef''>8 <d'' f''>8 <ds'' fs''>8 <d'' f''>8 <df'' ff''>8 }
mel.7 = { g'4 gs'4 g'4 gf'4 }
mel.8 = { bf'8 b'8 bf'8 b'8 bf'8 b'8 bf'8 b'8 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
