\version "2.26.0"
\language "english"

\header {
  title = "Pickup Header"
  tagline = ##f
}

% === PICKUP === (upbeat, the flute alone)
mel.0 = { g'4 }
% === AUFTAKT ===
bass.0 = { r4 }

% === BAR 1 === C major: I
mel.1 = { c''2 e''2 }
bass.1 = { c1 }

% === PICKUP === not a pickup any more
mel.2 = { d''1 }
bass.2 = { g,1 }

melody = { \clef treble \key c \major \time 4/4 \partial 4 \mel.0 | \mel.1 | \mel.2 | \bar "|." }

bassline = { \clef bass \key c \major \time 4/4 \partial 4 \bass.0 | \bass.1 | \bass.2 | \bar "|." }

\score {
  <<
    \new Staff \with { instrumentName = "Flute" shortInstrumentName = "Fl." midiInstrument = "flute" } \melody
    \new Staff \with { instrumentName = "Cello" shortInstrumentName = "Vc." midiInstrument = "cello" } \bassline
  >>
  \layout {}
  \midi {}
}
