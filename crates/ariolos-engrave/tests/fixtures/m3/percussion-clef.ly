\version "2.26.0"
\language "english"

\header { title = "Percussion Clef" tagline = ##f }

% Pitched notes on a percussion clef sit as on an alto clef (middle C on the middle line, LilyPond 2.26), the key signature too; bar 5 shows the same notes on a treble clef, bar 6 a key change.

mel.1 = { c'4 d'4 e'4 b4 }
mel.2 = { a4 g4 c''4 f''4 }
mel.3 = { cs'4 bf'4 <c' e' g'>2 }
mel.4 = { c4 c'''4 r2 }
mel.5 = { c'4 d'4 e'4 b4 }
mel.6 = { f'8 e'8 d'8 c'8 <d' f'>4 g4 }

mel = {
  \clef percussion \key g \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \clef treble \mel.5 | \clef percussion \key f \major \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "woodblock" } \mel
  \layout {}
  \midi {}
}
