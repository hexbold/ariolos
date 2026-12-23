\version "2.26.0"
\language "english"

\header { title = "Bar commands" tagline = ##f }

mel.0 = { g'4 }
sop.0 = { g'4 }
alt.0 = { e'4 }
ten.0 = { c'4 }
bas.0 = { c'4 }

mel.1 = { \tuplet 3/2 { c''8 d''8 e''8 } \grace { f''16 } e''4 \acciaccatura { d''8 } c''4 \appoggiatura { d''8 } c''4 }
sop.1 = { g''1 }
alt.1 = { e''1 }
ten.1 = { c''1 }
bas.1 = { g'1 }

mel.2 = { d''2 \clef bass d2 \tempo 4 = 80 }
sop.2 = { f''1 }
alt.2 = { d''1 }
ten.2 = { b'1 }
bas.2 = { g'1 }

mel.3 = { c2 \breathe c2 \caesura }
sop.3 = { e''1 }
alt.3 = { c''1 }
ten.3 = { g'1 }
bas.3 = { c'1 }

mel.4 = { e2 \clef treble e''2 }
sop.4 = { e''1 }
alt.4 = { c''1 }
ten.4 = { g'1 }
bas.4 = { c'1 }

mel.5 = { \ottava #1 d'''2. \ottava #0 }
sop.5 = { d''2. }
alt.5 = { b'2. }
ten.5 = { g'2. }
bas.5 = { g2. }

mel = {
  \clef treble \key c \major \time 4/4 \tempo 4 = 90 \mark \default \partial 4
  \mel.0 | \autoBeamOff \segnoMark \default \textMark "Solo" \mel.1 | \autoBeamOn \codaMark \default \textEndMark "to Coda"
  \repeat volta 2 { \mel.2 | } \alternative { { \mel.3 | } { \mel.4 | } }
  \jump "D.S. al Coda" \bar "||" \key g \major \time 3/4 \sectionLabel "Coda" \mel.5 | \fine \bar "|."
}
sop = {
  \voiceOne \clef treble \key c \major \time 4/4 \partial 4
  \sop.0 | \sop.1 | \repeat volta 2 { \sop.2 | } \alternative { { \sop.3 | } { \sop.4 | } }
  \bar "||" \key g \major \time 3/4 \sop.5 | \bar "|."
}
alt = {
  \voiceTwo \clef treble \key c \major \time 4/4 \partial 4
  \alt.0 | \alt.1 | \repeat volta 2 { \alt.2 | } \alternative { { \alt.3 | } { \alt.4 | } }
  \bar "||" \key g \major \time 3/4 \alt.5 | \bar "|."
}
ten = {
  \voiceThree \clef treble \key c \major \time 4/4 \partial 4
  \ten.0 | \ten.1 | \repeat volta 2 { \ten.2 | } \alternative { { \ten.3 | } { \ten.4 | } }
  \bar "||" \key g \major \time 3/4 \ten.5 | \bar "|."
}
bas = {
  \voiceFour \clef treble \key c \major \time 4/4 \partial 4
  \bas.0 | \bas.1 | \repeat volta 2 { \bas.2 | } \alternative { { \bas.3 | } { \bas.4 | } }
  \bar "||" \key g \major \time 3/4 \bas.5 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \mel
    \new Staff \with { instrumentName = "Choir" shortInstrumentName = "Ch." midiInstrument = "choir aahs" } <<
      \new Voice = "sop" \sop
      \new Voice = "alt" \alt
      \new Voice = "ten" \ten
      \new Voice = "bas" \bas
    >>
  >>
  \layout {}
  \midi {}
}
