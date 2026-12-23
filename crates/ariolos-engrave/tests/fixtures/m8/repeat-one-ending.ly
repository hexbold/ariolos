\version "2.26.0"
\language "english"

\header { title = "One ending" tagline = ##f }

% A repeat with a single ending: every pass plays it, so it closes with the repeat sign and its
% bracket names all passes, "1.2." for two and "1.–3." for three.
mel.1 = { c''2 e''2 }
mel.2 = { d''2 f''2 }
mel.3 = { e''1 }
mel.4 = { g''2 e''2 }
mel.5 = { f''2 d''2 }
mel.6 = { c''1 }

mel = {
  \clef treble \key c \major \time 4/4
  \repeat volta 2 { \mel.1 | } \alternative { { \mel.2 | } } \mel.3 |
  \repeat volta 3 { \mel.4 | } \alternative { { \mel.5 | } } \mel.6 | \bar "|."
}

\score {
  \new Staff \with { midiInstrument = "violin" } \mel
  \layout {}
  \midi {}
}
