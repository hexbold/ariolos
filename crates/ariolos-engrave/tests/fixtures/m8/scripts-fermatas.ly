\version "2.26.0"
\language "english"
\header { title = "Fermatas" tagline = ##f }
% The very short and the two Henze fermatas above, below and on whole-bar rests, beside the others.
mel.1 = { c''4\veryshortfermata c''4\henzeshortfermata c''4\henzelongfermata c''4\fermata }
mel.2 = { a'4_\veryshortfermata a'4_\henzeshortfermata a'4_\henzelongfermata a'4_\fermata }
mel.3 = { R1\veryshortfermata }
mel.4 = { R1\henzeshortfermata }
mel.5 = { R1_\henzelongfermata }
mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \bar "|."
}
\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
