\version "2.26.0"
\language "english"

\header { title = "tempo-text-two-streams" tagline = ##f }

vn.1 = { c''2 \tempo "Più mosso" d''2 }
vc.1 = { c2 \tempo "Più mosso" d2 }
vn.2 = { e''1 }
vc.2 = { e1 }

violin = {
  \clef treble \key c \major \time 4/4 \tempo "Andante"
  \vn.1 | \vn.2 | \bar "|."
}
cello = {
  \clef bass \key c \major \time 4/4
  \vc.1 | \vc.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { midiInstrument = "violin" } \violin
    \new Staff \with { midiInstrument = "cello" } \cello
  >>
  \layout {}
  \midi {}
}
