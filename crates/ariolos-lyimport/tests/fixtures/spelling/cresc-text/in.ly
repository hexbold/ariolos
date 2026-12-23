\version "2.26.0"
\language "english"

\header {
  title = "Crescendo Texts"
  tagline = ##f
}

% Every crescendo word sits on the last note before its ending, so no note starts inside the
% crescendo and LilyPond plays the same velocities.

mel.1 = { c''2 d''2\p_\markup { \italic "cresc." } }

mel.2 = { g''2\f e''2-\markup { \italic "dim." } }

mel.3 = { c''2\p d''2-\markup { \italic "cresc." } }

mel.4 = { g''2\mf e''2_\markup \italic { decresc. } }

mel.5 = { c''2\p d''2_"cresc." }

mel.6 = { <g'' b''>1\ff }

melody = { \clef treble \key c \major \time 4/4 \mel.1 | \mel.2 | \mel.3 | \mel.4 | \mel.5 | \mel.6 | \bar "|." }

\score {
  \new Staff \with { instrumentName = "Flute" midiInstrument = "flute" } \melody
  \layout {}
  \midi {}
}
