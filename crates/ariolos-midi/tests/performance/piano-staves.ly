\version "2.24.0"
\language "english"
% Dynamics in the upper staff, the lower one marked only once.
\score {
  \new PianoStaff <<
    \new Staff = "up" { c''1\p | c''1 | c''1\f }
    \new Staff = "down" { \clef bass c1 | c1\mp | c1 }
  >>
  \layout { }
  \midi { }
}
