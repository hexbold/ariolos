\version "2.26.0"
\language "english"

\header { title = "Swell" tagline = ##f }

% A crescendo hairpin followed at once by a diminuendo hairpin with no dynamic at the joint:
% the plain swell (bar 1), and with the first hairpin ended explicitly (bar 2). Both hairpins
% sit on one row with a small gap at the joint. Bar 3: the same with dynamics.

fl.1 = { c''4\< d''4 e''4\> f''4\! }
fl.2 = { c''4\< d''4 e''4\!\> f''4\! }
fl.3 = { c''4\p\< d''4 e''4\f\> f''4\p }
fl.4 = { c''1 }

flute = {
  \clef treble \key c \major \time 4/4
  \fl.1 | \fl.2 | \fl.3 | \fl.4 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \flute
  \layout {}
  \midi {}
}
