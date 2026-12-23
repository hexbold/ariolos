\version "2.26.0"
\language "english"

\header {
  title = "Bar Ranges"
  tagline = ##f
}

% The bars keep the numbers of an older, longer draft.

% Bars 1-2: Intro
% the melody enters (bars 1-2)
mel.1 = { c''1 }

mel.2 = { d''1 }

% VERSE: G major: V
mel.3 = { e''1 }

% the verse goes on in bar 4, after bar 3
mel.4 = { f''1 }

% Takte 5-6: Schluss
mel.5 = { g''1 }

mel.6 = { c''1 }

% Coda, played twice
mel.7 = { e''1 }

mel.8 = { e''1 }

mel.9 = { c''1 }

melody = {
  \clef treble \key c \major \time 4/4
  \mel.1 | \mel.2 | \mel.3 | \mel.4 |
  \mel.5 | \mel.6 | \mel.7 | \mel.8 |
  \mel.9 | \bar "|."
}

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
