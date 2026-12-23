\version "2.26.0"
\language "english"
\header { tagline = ##f }
mel.1 = { \ottava #1 c'''4 d'''4 e'''4 f'''4 }
mel.2 = { g'''4 f'''4 e'''4 d'''4 }
mel.3 = { c'''4 d'''4 e'''4 f'''4 }
mel.4 = { g'''4 f'''4 e'''4 d'''4 }
mel.5 = { c'''4 d'''4 e'''4 f'''4 }
mel.6 = { g'''4 f'''4 e'''4 d'''4 }
mel.7 = { c'''4 d'''4 e'''4 f'''4 }
mel.8 = { g'''4 f'''4 e'''4 d'''4 }
mel.9 = { c'''4 d'''4 e'''4 f'''4 }
mel.10 = { g'''4 f'''4 e'''4 d'''4 }
mel.11 = { c'''4 d'''4 e'''4 f'''4 }
mel.12 = { g'''4 f'''4 e'''4 d'''4 \ottava #0 }
mel = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \mel.7 | \mel.8 | \mel.9 | \mel.10 | \mel.11 | \mel.12 | }
\score { \new Staff \with { midiInstrument = "violin" } \mel \layout {} \midi {} }
