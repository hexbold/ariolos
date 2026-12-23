\version "2.26.0"
\language "english"

\header {
  title = "Bar Ranges"
  tagline = ##f
}

% The bars keep the numbers of an older, longer draft.

% === BAR 17-18 === Intro
% the melody enters (bars 17-18)
mel.17 = { c''1 }
mel.18 = { d''1 }

% === VERSE (bar 19) === G major: V
mel.19 = { e''1 }

% the verse goes on in bar 20, after bar 19
mel.20 = { f''1 }

% === TAKT 21-22 === Schluss
mel.21 = { g''1 }
mel.22 = { c''1 }

% === BAR 23-24 === Coda, played twice
mel.23 = { e''1 }
mel.24 = { c''1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.17 | \mel.18 | \mel.19 | \mel.20 | \mel.21 | \mel.22 |
  \repeat unfold 2 { \mel.23 | } \mel.24 |
  \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
