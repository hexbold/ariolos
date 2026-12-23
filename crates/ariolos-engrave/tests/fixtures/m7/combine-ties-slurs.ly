\version "2.26.0"
\language "english"

\header { title = "Combine Ties and Slurs" tagline = ##f }

% Two trumpets: a unison tie into a bar of two voices (so the tied half bar prints two voices too), a slur from a2 into two voices, a solo tied over the bar line, an answer, a2 to end.

tpa.1 = { c''2\mf( d''2~ }
tpb.1 = { c''2\mf( d''2~ }

tpa.2 = { d''2 e''2) }
tpb.2 = { d''4 b'4 c''2) }

tpa.3 = { g'1~ }
tpb.3 = { R1 }

tpa.4 = { g'2 r2 }
tpb.4 = { r2 g'2 }

tpa.5 = { c''1\fermata }
tpb.5 = { c''1\fermata }

trumpetOne = {
  \clef treble \key c \major \time 4/4
  \tpa.1 | \tpa.2 | \tpa.3 | \tpa.4 | \tpa.5 | \bar "|."
}
trumpetTwo = {
  \clef treble \key c \major \time 4/4
  \tpb.1 | \tpb.2 | \tpb.3 | \tpb.4 | \tpb.5 | \bar "|."
}

\score {
  <<
    \new Staff \with { instrumentName = "Trumpet 1" shortInstrumentName = "Tpt. 1" midiInstrument = "trumpet" } \trumpetOne
    \new Staff \with { instrumentName = "Trumpet 2" shortInstrumentName = "Tpt. 2" midiInstrument = "trumpet" } \trumpetTwo
  >>
  \layout {}
  \midi {}
}
