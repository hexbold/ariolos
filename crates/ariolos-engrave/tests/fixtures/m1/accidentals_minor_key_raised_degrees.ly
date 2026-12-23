\version "2.26.0"
\language "english"

\header { title = "Minor-Key Accidentals" tagline = ##f }

% Raised degrees against minor signatures, naturals and double sharps.

mel.1 = { a''4 gs''8 fs''8 es''4 fs''8 e''8 }
mel.2 = { d''8 cs''8 ds''8 es''8 fs''2 }
mel.3 = { g'8 a'8 b'8 c''8 d''8 c''8 bf'8 af'8 }
mel.4 = { g'4 b'4 c''2 }
mel.5 = { ds''8 e''8 fss''8 gs''8 b''8 gs''8 fs''8 e''8 }
mel.6 = { ds''4 fss''4 gs''2 }

mel = {
  \clef treble \key fs \minor \time 4/4
  \mel.1 | \mel.2 | \key c \minor \mel.3 | \mel.4 | \key gs \minor \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
