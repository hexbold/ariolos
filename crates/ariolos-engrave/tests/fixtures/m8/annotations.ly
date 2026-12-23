\version "2.26.0"
\language "english"

\header { title = "Ann" tagline = ##f }

% COMPOSITION NOTES
% Style: test

fl.1 = { c''1 }
bc.1 = { c1 }

% a free comment above measure 2
%@allow piano.span b1 fl
fl.2 = { R1 }
bc.2 = { R1 }

flPart = { \clef treble \key c \major \time 4/4 \fl.1 | \fl.2 | \bar "|." }
bcPart = { \clef bass \key c \major \time 4/4 \bc.1 | \bc.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \flPart
    %@instrument wind.reed.clarinet.bass
    \new Staff \with { instrumentName = "Bass Clarinet" shortInstrumentName = "B. Cl." midiInstrument = "clarinet" } \bcPart
  >>
  \layout {}
  \midi {}
}
