\version "2.26.0"
\language "english"

\header { title = "Four Voice Roles" tagline = ##f }

% Four voice-role streams on one staff (voiceOne to voiceFour), a silent bar in the third.

va.1 = { g''2 f''2 }
vb.1 = { c''2 d''2 }
vc.1 = { e''2 a''2 }
vd.1 = { g'2 b'2 }

va.2 = { e''4 f''4 g''2 }
vb.2 = { g'4 a'4 b'2 }
vc.2 = { s1 }
vd.2 = { c'2 g'2 }

va.3 = { e''1 }
vb.3 = { g'1 }
vc.3 = { c''1 }
vd.3 = { c'1 }

va = {
  \voiceOne \clef treble \key c \major \time 4/4
  \va.1 | \va.2 | \va.3 | \bar "|."
}
vb = {
  \voiceTwo \clef treble \key c \major \time 4/4
  \vb.1 | \vb.2 | \vb.3 | \bar "|."
}
vc = {
  \voiceThree \clef treble \key c \major \time 4/4
  \vc.1 | \vc.2 | \vc.3 | \bar "|."
}
vd = {
  \voiceFour \clef treble \key c \major \time 4/4
  \vd.1 | \vd.2 | \vd.3 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "church organ" } <<
    \new Voice = "va" \va
    \new Voice = "vb" \vb
    \new Voice = "vc" \vc
    \new Voice = "vd" \vd
  >>
  \layout {}
  \midi {}
}
