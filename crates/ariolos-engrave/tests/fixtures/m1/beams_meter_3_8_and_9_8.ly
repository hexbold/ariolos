\version "2.26.0"
\language "english"

\header { title = "Passepied and Gigue Beams" tagline = ##f }

% 3/8 with sixteenths, then 9/8.

mel.1 = { d''16 e''16 fs''16 g''16 a''8 }
mel.2 = { b''8 a''8 g''8 }
mel.3 = { fs''16 e''16 d''16 cs''16 d''8 }
mel.4 = { a'8 d''8 fs''8 e''8 d''8 cs''8 d''4. }
mel.5 = { g''8 fs''8 e''8 d''8 e''8 fs''8 d''4. }

mel = {
  \clef treble \key d \major \time 3/8
  \mel.1 | \mel.2 | \mel.3 | \time 9/8 \mel.4 | \mel.5 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
