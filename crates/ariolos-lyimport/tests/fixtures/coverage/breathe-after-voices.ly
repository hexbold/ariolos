% expect: music.unattached
% what: breath:place
\version "2.26.0"
\language "english"

\header { title = "breathe-after-voices" tagline = ##f }

% A breath mark after << \\ >>, which holds no note of the bar's own voice.

mel.1 = { c''2 << { d''2 } \\ { b'2 } >> \breathe }
mel.2 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "flute" } \mel
  \layout {}
  \midi {}
}
