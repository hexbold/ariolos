\version "2.26.0"
\language "english"

\header {
  title = "Printed and Played"
  tagline = ##f
}

% bar 1
rh.1 = { e''4-. d''4 c''2 }
lh.1 = { c'2 g2 }
% bar 2
rh.2 = { d''4 e''4 c''2 }
lh.2 = { g2 c2 }

upper = { \clef treble \key c \major \time 4/4 \tempo 4 = 90 \rh.1 | \rh.2 | \bar "|." }
lower = { \clef bass \key c \major \time 4/4 \lh.1 | \lh.2 | \bar "|." }

\score {
  \new PianoStaff \with { instrumentName = "Piano" } <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower
  >>
  \layout { }
}

% The MIDI score: the same music, articulated.
\include "articulate.ly"

\score {
  \articulate <<
    \new Staff = "upper" \upper
    \new Staff = "lower" \lower % left hand
  >>
  \midi {
    % the tempo is in the music
  }
}
