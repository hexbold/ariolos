\version "2.26.0"
\language "english"
\header { title = "Repeat ties and let-ring marks" tagline = ##f }

mel.1 = { cs''4\repeatTie f''2.\laissezVibrer }
mel.2 = { <c'\repeatTie e'>2 <c' e'\laissezVibrer>2 }
mel.3 = { <c'' e'' g''>2^\repeatTie <c'' e'' g''>2_\laissezVibrer }
mel.4 = { c'2~ c'2\repeatTie }
mel.5 = { g'2\laissezVibrer~ g'2 }
mel.6 = { c''2.^\laissezVibrer g'4 }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|." }
\score { \new Staff \with { midiInstrument = "violin" } \melody \layout {} \midi {} }
