\version "2.24.0"
\language "english"
% The held crescendo on a piano: velocity only.
\score {
  \new PianoStaff <<
    \new Staff = "up" { \tempo 4 = 60 c''1\p\<~ | c''1 | r1\f }
    \new Staff = "down" << \new Voice = "leftHand" { \clef bass c1~ | c1 | r1 }
      \new Voice = "pedalControl" { s1\sustainOn | s1\sustainOff\sustainOn | s1\sustainOff } >>
  >>
  \layout { }
  \midi { }
}
