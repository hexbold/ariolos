\version "2.26.0"
\language "english"

\header { title = "Treble Positions" tagline = ##f }

% Every staff position from -12 to +11 steps around the middle line, ledger lines up to four below and three above.

mel.1 = { d4 e4 f4 g4 }
mel.2 = { a4 b4 c'4 d'4 }
mel.3 = { e'4 f'4 g'4 a'4 }
mel.4 = { b'4 c''4 d''4 e''4 }
mel.5 = { f''4 g''4 a''4 b''4 }
mel.6 = { c'''4 d'''4 e'''4 f'''4 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
