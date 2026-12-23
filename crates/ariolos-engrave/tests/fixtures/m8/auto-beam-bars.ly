\version "2.26.0"
\language "english"
\header { title = "Beaming state across bars" tagline = ##f }
mel.1 = { c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8 }
mel.2 = { c''8[ d''8 e''8 f''8] g''8 a''8 b''8 c'''8 }
mel.3 = { c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8 }
mel.4 = { c''8 d''8 e''8 f''8 \autoBeamOff g''8 a''8 b''8 c'''8 }
mel.5 = { c''8 d''8 e''8 f''8 g''8 a''8 b''8 c'''8 }
mel = { \clef treble \key c \major \time 4/4 \autoBeamOff \mel.1 | \mel.2 | \autoBeamOn \mel.3 | \mel.4 | \mel.5 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
