% expect: tempo.differs
\version "2.26.0"
\language "english"

\header { title = "tempo-differs-bar-end" tagline = ##f }

% A tempo after the last note of bar 1 in the lower staff meets another tempo that the first
% stream's assembly writes before bar 2.

vn.1 = { c''1 }
vc.1 = { c1 \tempo 4 = 100 }
vn.2 = { e''1 }
vc.2 = { e1 }

violin = {
  \clef treble \key c \major \time 4/4 \tempo "Andante" 4 = 72
  \vn.1 | \tempo 4 = 120 \vn.2 | \bar "|."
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
