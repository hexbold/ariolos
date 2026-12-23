\version "2.26.0"
\language "english"
\header { title = "Three voices: stem tips clear whole heads" tagline = ##f }
up.1 = { c''1 }
down.1 = { f4 g4 a4 b4 }
third.1 = { b4 c'4 d'4 e'4 }
up.2 = { d''1 }
down.2 = { g4 a4 b4 c'4 }
third.2 = { c'4 d'4 e'4 f'4 }
up.3 = { e''1 }
down.3 = { a4 b4 c'4 d'4 }
third.3 = { d'4 e'4 f'4 g'4 }
up.4 = { c''4 d''4 e''4 f''4 }
down.4 = { c''4 d''4 e''4 f''4 }
third.4 = { s1 }
up = { \voiceOne \clef treble \key c \major \time 4/4 \up.1 | \up.2 | \up.3 | \up.4 | }
down = { \voiceTwo \clef treble \key c \major \time 4/4 \down.1 | \down.2 | \down.3 | \down.4 | }
third = { \voiceThree \clef treble \key c \major \time 4/4 \third.1 | \third.2 | \third.3 | \third.4 | }
\score { \new Staff \with { midiInstrument = "acoustic grand" } << \new Voice \up \new Voice \down \new Voice \third >> \layout {} \midi {} }
