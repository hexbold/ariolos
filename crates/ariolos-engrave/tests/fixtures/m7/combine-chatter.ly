\version "2.26.0"
\language "english"

\header { title = "Combine Chatter" tagline = ##f }

% Two horns in a 12/8 hocket: each eighth alone would be a label of its own, so the bar prints two voices after the first note; then a2 with a hairpin.

hna.1 = { R1. }
hnb.1 = { R1. }

hna.2 = { e'8 r8 e'8 r8 e'8 r8 e'8 r8 e'8 r8 e'8 r8 }
hnb.2 = { r8 b8 r8 b8 r8 b8 r8 b8 r8 b8 r8 b8 }

hna.3 = { e'4.\> b2.\! r4. }
hnb.3 = { e'4.\> b2.\! r4. }

hna.4 = { R1. }
hnb.4 = { R1. }

hornOne = {
  \clef treble \key c \major \time 12/8
  \hna.1 | \hna.2 | \hna.3 | \hna.4 | \bar "|."
}
hornTwo = {
  \clef treble \key c \major \time 12/8
  \hnb.1 | \hnb.2 | \hnb.3 | \hnb.4 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Horn 1" shortInstrumentName = "Hn. 1" midiInstrument = "french horn" } \hornOne
    \new Staff \with { instrumentName = "Horn 2" shortInstrumentName = "Hn. 2" midiInstrument = "french horn" } \hornTwo
  >>
  \layout {}
  \midi {}
}
