\version "2.26.0"
\language "english"

\header { title = "Modes" tagline = ##f }

% Church modes with signatures: dorian, phrygian, lydian, mixolydian, locrian, and accidentals against them.

mel.1 = { a'4 b'4 c''4 fs''4 }
mel.2 = { f''4 e''4 d''4 c''4 }
mel.3 = { fs'4 g'4 a'4 cs''4 }
mel.4 = { c''4 b'4 a'4 g'4 }
mel.5 = { bf'4 c''4 d''4 e''4 }
mel.6 = { ef''4 d''4 c''4 bf'4 }
mel.7 = { ef'4 f'4 g'4 df''4 }
mel.8 = { d''4 c''4 bf'4 af'4 }
mel.9 = { cs''4 d''4 e''4 fs''4 }
mel.10 = { c''4 b'4 a'4 g'4 }
mel.11 = { g'4 a'4 bf'4 e''4 }
mel.12 = { g'1 }

mel = {
  \clef treble \key a \dorian \time 4/4
  \mel.1 | \mel.2 |
  \key fs \phrygian
  \mel.3 | \mel.4 |
  \key bf \lydian
  \mel.5 | \mel.6 |
  \key ef \mixolydian
  \mel.7 | \mel.8 |
  \key cs \locrian
  \mel.9 | \mel.10 |
  \key g \dorian
  \mel.11 | \mel.12 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "oboe" } \mel
  \layout {}
  \midi {}
}
