\version "2.26.0"
\language "english"

\header { title = "Global Helper" tagline = ##f }

% Score-wide settings, written once.
globalMusic = { \key d \major \time 3/4 \tempo "Andante" 4 = 76 }

fl.1 = { d''2. }
vc.1 = { d2. }

fl.2 = { a'2. }
vc.2 = { a,2. }

fl = {
  \fl.1 | \fl.2 | \bar "|."
}
vc = {
  \vc.1 | \vc.2 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } { \globalMusic \clef treble \fl }
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } { \globalMusic \clef bass \vc }
  >>
  \layout {}
  \midi {}
}
