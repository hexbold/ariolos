% expect: bar.placement
% what: \tempo
\version "2.26.0"
\language "english"

\header { title = "tempo-after-last-note-voices" tagline = ##f }

% A tempo after the last note of the last bar, inside a voice of << \\ >>: no bar follows for
% it to act on.

mel.1 = { c''1 }
mel.2 = { << { c''2 d''2 \tempo "Lento" } \\ { e'1 } >> }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
