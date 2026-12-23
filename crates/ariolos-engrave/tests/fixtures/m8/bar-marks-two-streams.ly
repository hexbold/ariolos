\version "2.26.0"
\language "english"

\header { title = "bar marks two streams" tagline = ##f }

% Bar marks in the first stream's assembly and the same ones in the second's: drawn once.
vn.1 = { c''4 d''4 e''4 f''4 }
vc.1 = { c1 }
vn.2 = { g''2 e''2 }
vc.2 = { e1 }
vn.3 = { d''4 c''4 b'4 a'4 }
vc.3 = { f1 }
vn.4 = { g'1 }
vc.4 = { g1 }

violin = {
  \clef treble \key c \major \time 4/4
  \vn.1 | \segnoMark \default \vn.2 | \vn.3 | \jump "D.S." \vn.4 | \bar "|."
}
cello = {
  \clef bass \key c \major \time 4/4
  \vc.1 | \segnoMark \default \vc.2 | \vc.3 | \jump "D.S." \vc.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \violin
    \new Staff \with { midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
