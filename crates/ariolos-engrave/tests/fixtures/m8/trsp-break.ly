\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { c''4\startTrillSpan d''4 e''4 f''4 }
mel.2 = { g''4 a''4 g''4 f''4 }
mel.3 = { g''4 a''4 g''4 f''4 }
mel.4 = { g''4 a''4 g''4 f''4 }
mel.5 = { g''4 a''4 g''4 f''4 }
mel.6 = { g''4 a''4 g''4 f''4 }
mel.7 = { g''4 a''4 g''4 f''4 }
mel.8 = { g''4 a''4 g''4 f''4 }
mel.9 = { g''4 a''4 g''4 f''4 }
mel.10 = { g''4 a''4 g''4 f''4 }
mel.11 = { e''4 d''4 c''4 b'4\stopTrillSpan }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
