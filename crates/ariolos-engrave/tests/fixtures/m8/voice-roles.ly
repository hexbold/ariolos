\version "2.26.0"
\language "english"

\header { title = "Roles" tagline = ##f }

sop.1 = { e''2 d''2 }
alt.1 = { c''4 b'4 a'2 }
ten.1 = { g'2 f'2 }
bas.1 = { c'4 d'4 e'2 }

sop.2 = { c''1 }
alt.2 = { s1 }
ten.2 = { e'1 }
bas.2 = { s1 }

soprano = { \voiceOne \clef treble \key c \major \time 4/4 \sop.1 | \sop.2 | \bar "|." }
alto = { \voiceTwo \clef treble \key c \major \time 4/4 \alt.1 | \alt.2 | \bar "|." }
tenor = { \voiceThree \clef treble \key c \major \time 4/4 \ten.1 | \ten.2 | \bar "|." }
bass = { \voiceFour \clef treble \key c \major \time 4/4 \bas.1 | \bas.2 | \bar "|." }

\score {
  \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "soprano" \soprano \new Voice = "alto" \alto \new Voice = "tenor" \tenor \new Voice = "bass" \bass >>
  \layout {}
  \midi {}
}
