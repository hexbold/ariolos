\version "2.26.0"
\language "english"

\header { title = "Eighth-Note Pickup in 6/8" tagline = ##f }

% A one-eighth pickup in 6/8; the first full bar starts after a short measure.

mel.0 = { d''8 }
mel.1 = { g''4 fs''8 e''4 d''8 }
mel.2 = { c''4 b'8 a'4 g'8 }
mel.3 = { b'8 c''8 d''8 e''8 d''8 c''8 }
mel.4 = { b'4. d''4. }
mel.5 = { g''4 fs''8 e''8 d''8 c''8 }
mel.6 = { b'4 a'8 g'4. }

mel = {
  \clef treble \key g \major \time 6/8 \partial 8
  \mel.0 | \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "acoustic grand" } \mel
  \layout {}
  \midi {}
}
