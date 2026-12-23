\version "2.26.0"
\language "english"

\header { title = "A Fermata on the First Note of a Leaping Slur" tagline = ##f }

% A fermata or an ornament on the first note of a slur that leaps up steeply stays at its note,
% and the slur starts beyond it.

fl.1 = { c''4\fermata( ef'''4) c''4\trill( e'''4) }
fl.2 = { c''4\fermata( bf''4) c''4\turn( ef'''4) }
fl.3 = { c''1 }

flPart = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flPart
  \layout {}
  \midi {}
}
