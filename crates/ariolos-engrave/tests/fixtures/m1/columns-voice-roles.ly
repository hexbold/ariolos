\version "2.26.0"
\language "english"

\header { title = "Voice Roles" tagline = ##f }

% Two voice-role streams per staff (choir on two staves): unisons, seconds, crossings, a silent bar.

sop.1 = { e''4 d''4 c''4 d''4 }
alt.1 = { c''4 b'4 c''4 b'4 }
ten.1 = { g4 g4 e4 g4 }
bas.1 = { c4 g,4 a,4 g,4 }

sop.2 = { e''2 e''4 f''4 }
alt.2 = { c''4 d''4 e''2 }
ten.2 = { g2 b2 }
bas.2 = { c2 a2 }

sop.3 = { d''2. c''4 }
alt.3 = { b'2. g'4 }
ten.3 = { s1 }
bas.3 = { g,2 c2 }

sop = {
  \voiceOne \clef treble \key c \major \time 4/4
  \sop.1 | \sop.2 | \sop.3 | \bar "|."
}
alt = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \alt.1 | \alt.2 | \alt.3 | \bar "|."
}
ten = {
  \voiceOne \clef bass \key c \major \time 4/4
  \ten.1 | \ten.2 | \ten.3 | \bar "|."
}
bas = {
  \voiceTwo \clef bass \key c \major \time 4/4
  \bas.1 | \bas.2 | \bas.3 | \bar "|."
}

\score {
  \new ChoirStaff <<
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "sop" \sop \new Voice = "alt" \alt >>
    \new Staff \with { midiInstrument = "choir aahs" } << \new Voice = "ten" \ten \new Voice = "bas" \bas >>
  >>
  \layout {}
  \midi {}
}
